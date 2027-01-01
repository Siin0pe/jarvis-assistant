//! The pages of the plugins' windows (`[front.window]`), served to the HUD
//! under the `jarvis-plugin` scheme: `jarvis-plugin://localhost/<plugin
//! id>/<file>`, `http://jarvis-plugin.localhost/<plugin id>/<file>` on
//! Windows (`WebView2` serves a custom scheme as `http`). Only the folder of a
//! declared page is served, nothing above it, and every answer carries the
//! page's own CSP: its scripts and styles from that folder, no connection,
//! no frame. The HUD loads the page in a sandboxed `iframe` of an opaque
//! origin, which reaches the HUD only through `postMessage`.
//!
//! A page has no network, so a plugin's catalogues (`texts/<lang>.ftl`,
//! ADR-0248) are served to it as the module `texts.js` of its page folder.
//! They are untrusted: read bounded and checked before they are served.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use jarvis_protocol::{
    CATALOGUE_MAX_BYTES, CatalogueError, CatalogueSource, Catalogues, Lang, PluginCatalogues,
    PluginId, PluginManifest,
};
use soft_canonicalize::soft_canonicalize;
use tauri::http::{Response, StatusCode, header};

/// The scheme the pages are served under.
pub(crate) const SCHEME: &str = "jarvis-plugin";

/// The CSP of every page: nothing but its own folder's scripts, styles,
/// images and fonts; no connection (the HUD's IPC included), no frame, no
/// form, no `<base>`.
pub(crate) const PAGE_CSP: &str = "default-src 'none'; script-src 'self'; \
     style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self'; \
     connect-src 'none'; frame-src 'none'; form-action 'none'; base-uri 'none'";

/// The folder of a plugin's catalogues, in the plugin's folder.
const TEXTS_FOLDER: &str = "texts";

/// The module a page imports its plugin's catalogues from.
const TEXTS_MODULE: &str = "texts.js";

/// The resolved folders of a plugin with a window.
#[derive(Debug)]
struct Folders {
    plugin: PathBuf,
    page: PathBuf,
}

/// Each plugin's served folders.
#[derive(Debug, Clone, Default)]
pub(crate) struct PluginWindows(Arc<BTreeMap<PluginId, Folders>>);

impl PluginWindows {
    /// The served folders of `plugins`, each `(folder name, manifest)` under
    /// `root`. A page folder that resolves outside its plugin's folder (a
    /// link elsewhere) or is missing is left out and logged. Blocking file
    /// I/O.
    pub(crate) fn of<'a>(
        root: &Path,
        plugins: impl IntoIterator<Item = (&'a str, &'a PluginManifest)>,
    ) -> Self {
        let mut folders = BTreeMap::new();
        for (folder, manifest) in plugins {
            let Some(window) = manifest.front.as_ref().and_then(|f| f.window.as_ref()) else {
                continue;
            };
            let Some((page_folder, _page)) = window.split() else {
                continue;
            };
            let id = manifest.plugin.id.clone();
            match served_folders(&root.join(folder), page_folder) {
                Some(served) => {
                    folders.insert(id, served);
                }
                None => {
                    tracing::warn!(plugin = %id.as_str(), "window folder missing or outside its plugin");
                }
            }
        }
        Self(Arc::new(folders))
    }

    /// The file a request's `path` names (`/<plugin id>/<file>`), resolved
    /// inside its plugin's served folder; `None` for an unknown plugin, a
    /// missing file, or a path that leaves the folder.
    pub(crate) fn file(&self, path: &str) -> Option<PathBuf> {
        let (id, file) = path.strip_prefix('/')?.split_once('/')?;
        let folder = &self.0.get(&PluginId::new(id))?.page;
        let inside = !file.is_empty()
            && !file.contains(['\\', ':'])
            && file.split('/').all(|part| !part.is_empty() && part != "..");
        if !inside {
            return None;
        }
        let path = soft_canonicalize(folder.join(file)).ok()?;
        (path.starts_with(folder) && path.is_file()).then_some(path)
    }

    /// The plugin whose catalogues `path` asks for: `/<plugin id>/texts.js`
    /// of a plugin that ships a `texts` folder.
    fn texts_asked(&self, path: &str) -> Option<PluginId> {
        let (id, file) = path.strip_prefix('/')?.split_once('/')?;
        let id = PluginId::new(id);
        let folders = self.0.get(&id)?;
        (file == TEXTS_MODULE && folders.plugin.join(TEXTS_FOLDER).is_dir()).then_some(id)
    }

    /// The module of `plugin`'s catalogues, one source per language it
    /// ships; `None`, logged, when they are refused.
    fn texts_module(&self, plugin: &PluginId) -> Option<Vec<u8>> {
        let sources = Catalogues::plugin_sources(self, plugin, &Lang::ALL)
            .inspect_err(|err| {
                tracing::warn!(plugin = %plugin.as_str(), error = %err, "catalogues refused");
            })
            .ok()?;
        let sources: BTreeMap<&str, &str> = sources
            .iter()
            .map(|(lang, source)| (lang.code(), source.as_str()))
            .collect();
        let json = serde_json::to_string(&sources).ok()?;
        Some(format!("export default {json};\n").into_bytes())
    }
}

impl PluginCatalogues for PluginWindows {
    fn catalogue(
        &self,
        plugin: &PluginId,
        lang: Lang,
    ) -> Result<Option<CatalogueSource>, CatalogueError> {
        let Some(folders) = self.0.get(plugin) else {
            return Ok(None);
        };
        let file = folders
            .plugin
            .join(TEXTS_FOLDER)
            .join(format!("{}.ftl", lang.code()));
        if !file.exists() {
            return Ok(None);
        }
        // A link out of the plugin, or a pipe that would block, is not read.
        let file = soft_canonicalize(file).map_err(unreadable)?;
        if !file.starts_with(&folders.plugin) || !file.is_file() {
            return Err(CatalogueError::Unreadable);
        }
        // One byte past the bound, so a longer file is refused, not cut.
        let limit = u64::try_from(CATALOGUE_MAX_BYTES)
            .unwrap_or(u64::MAX)
            .saturating_add(1);
        let mut bytes = Vec::new();
        File::open(file)
            .and_then(|file| file.take(limit).read_to_end(&mut bytes))
            .map_err(unreadable)?;
        if bytes.len() > CATALOGUE_MAX_BYTES {
            return Err(CatalogueError::TooLarge);
        }
        let text = String::from_utf8(bytes).map_err(unreadable)?;
        CatalogueSource::new(text).map(Some)
    }
}

/// Logs why a catalogue file could not be read, which the error does not say.
fn unreadable(err: impl std::fmt::Display) -> CatalogueError {
    tracing::warn!(error = %err, "a catalogue file cannot be read");
    CatalogueError::Unreadable
}

/// The resolved folder of `plugin`, and its `page` folder if it is a folder
/// inside it.
fn served_folders(plugin: &Path, page: &str) -> Option<Folders> {
    let plugin = soft_canonicalize(plugin).ok()?;
    let page = soft_canonicalize(plugin.join(page)).ok()?;
    (page.starts_with(&plugin) && page != plugin && page.is_dir())
        .then_some(Folders { plugin, page })
}

/// The answer to a request for `path`: the file with its type and the
/// page's CSP, or 404. Blocking file I/O.
pub(crate) fn respond(windows: &PluginWindows, path: &str) -> Response<Vec<u8>> {
    let found = match windows.texts_asked(path) {
        Some(plugin) => windows
            .texts_module(&plugin)
            .map(|bytes| (PathBuf::from(TEXTS_MODULE), bytes)),
        None => windows
            .file(path)
            .and_then(|file| std::fs::read(&file).ok().map(|bytes| (file, bytes))),
    };
    // The page's frame has an opaque origin, so its module scripts are
    // fetched in CORS mode with `Origin: null`: its own files must say any
    // origin may read them. They are a plugin's static files, which only
    // the application's webviews reach.
    let builder = Response::builder()
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .header(header::CONTENT_SECURITY_POLICY, PAGE_CSP)
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .header(header::CACHE_CONTROL, "no-store");
    let response = match found {
        Some((file, bytes)) => builder
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, mime(&file))
            .body(bytes),
        None => builder.status(StatusCode::NOT_FOUND).body(Vec::new()),
    };
    response.unwrap_or_else(|err| {
        tracing::warn!(error = %err, "a window page's answer could not be built");
        Response::new(Vec::new())
    })
}

/// The type of a page's file, by its extension; `application/octet-stream`
/// for any other, which the page cannot run (`nosniff`).
fn mime(file: &Path) -> &'static str {
    match file.extension().and_then(|e| e.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("js" | "mjs") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("woff2") => "font/woff2",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests;
