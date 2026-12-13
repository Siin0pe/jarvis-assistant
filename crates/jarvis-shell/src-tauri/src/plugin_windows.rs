//! The pages of the plugins' windows (`[front.window]`), served to the HUD
//! under the `jarvis-plugin` scheme: `jarvis-plugin://localhost/<plugin
//! id>/<file>`, `http://jarvis-plugin.localhost/<plugin id>/<file>` on
//! Windows (`WebView2` serves a custom scheme as `http`). Only the folder of a
//! declared page is served, nothing above it, and every answer carries the
//! page's own CSP: its scripts and styles from that folder, no connection,
//! no frame. The HUD loads the page in a sandboxed `iframe` of an opaque
//! origin, which reaches the HUD only through `postMessage`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use jarvis_protocol::{PluginId, PluginManifest};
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

/// Each plugin's served folder: the resolved folder of its window's page.
#[derive(Debug, Clone, Default)]
pub(crate) struct PluginWindows(Arc<BTreeMap<PluginId, PathBuf>>);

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
            match served_folder(&root.join(folder), page_folder) {
                Some(path) => {
                    folders.insert(id, path);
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
        let folder = self.0.get(&PluginId::new(id))?;
        let inside = !file.is_empty()
            && !file.contains(['\\', ':'])
            && file.split('/').all(|part| !part.is_empty() && part != "..");
        if !inside {
            return None;
        }
        let path = soft_canonicalize(folder.join(file)).ok()?;
        (path.starts_with(folder) && path.is_file()).then_some(path)
    }
}

/// The resolved `folder` of `plugin`, if it is a folder inside it.
fn served_folder(plugin: &Path, folder: &str) -> Option<PathBuf> {
    let plugin = soft_canonicalize(plugin).ok()?;
    let path = soft_canonicalize(plugin.join(folder)).ok()?;
    (path.starts_with(&plugin) && path != plugin && path.is_dir()).then_some(path)
}

/// The answer to a request for `path`: the file with its type and the
/// page's CSP, or 404. Blocking file I/O.
pub(crate) fn respond(windows: &PluginWindows, path: &str) -> Response<Vec<u8>> {
    let found = windows
        .file(path)
        .and_then(|file| std::fs::read(&file).ok().map(|bytes| (file, bytes)));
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
