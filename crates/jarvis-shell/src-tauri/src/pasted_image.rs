//! An image pasted in a request, saved where the user says: a request
//! carries paths, so the image becomes a file (ADR-0126).
//!
//! The shell opens the system's dialog, writes the file and gives the page
//! its path. The page never holds a right to write: taken over, it can only
//! open this dialog, where the user chooses the place.

use std::path::Path;

use anyhow::Context as _;
use jarvis_protocol::Lang;
use tauri::ipc::{InvokeBody, Request};
use tauri::{Manager, Runtime, Window};
use tauri_plugin_dialog::{DialogExt, FileDialogBuilder, FilePath};
use tokio::sync::oneshot;

use crate::bridge::Bridge;
use crate::clock::SystemClock;
use jarvis_core::Clock as _;

/// The kinds of image a paste saves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Png,
    Jpeg,
}

impl Kind {
    /// The kind of the image in `bytes`, told by its signature; `None` for
    /// anything else, which is never written.
    fn of(bytes: &[u8]) -> Option<Self> {
        if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            Some(Self::Png)
        } else if bytes.starts_with(b"\xff\xd8\xff") {
            Some(Self::Jpeg)
        } else {
            None
        }
    }

    /// Its name in the dialog, and its extensions, the usual one first.
    const fn filter(self) -> (&'static str, &'static [&'static str]) {
        match self {
            Self::Png => ("PNG", &["png"]),
            Self::Jpeg => ("JPEG", &["jpg", "jpeg"]),
        }
    }
}

/// The dialog's title.
const fn title(lang: Lang) -> &'static str {
    match lang {
        Lang::Fr => "Enregistrer l'image à joindre",
        Lang::En => "Save the image to attach",
    }
}

/// Asks the user where to save the image in the request's body and answers
/// the path it was written at; `None` when they closed the dialog
/// (`invoke("save_image", bytes)`).
#[tauri::command]
pub(crate) async fn save_image<R: Runtime>(
    window: Window<R>,
    request: Request<'_>,
) -> Result<Option<String>, String> {
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err("the image's bytes are the body of the call".to_owned());
    };
    let Some(bridge) = window.try_state::<Bridge>() else {
        return Err("the core is not started".to_owned());
    };
    let lang = bridge.jarvis.settings().language;
    // A copy: the call lends its body, and the writing thread outlives it.
    save(&window, bytes.clone(), lang).await.map_err(|err| {
        // Without the path, which is the user's.
        tracing::warn!("a pasted image was not saved");
        format!("{err:#}")
    })
}

async fn save<R: Runtime>(
    window: &Window<R>,
    bytes: Vec<u8>,
    lang: Lang,
) -> anyhow::Result<Option<String>> {
    let kind = Kind::of(&bytes).context("only a PNG or a JPEG image is saved")?;
    let (name, extensions) = kind.filter();
    let extension = extensions.first().copied().unwrap_or_default();
    let dialog = window
        .dialog()
        .file()
        .set_parent(window)
        .set_title(title(lang))
        .set_file_name(format!("image-{}.{extension}", SystemClock.now().get()))
        .add_filter(name, extensions);
    let Some(chosen) = ask(dialog).await? else {
        return Ok(None);
    };
    let path = chosen.into_path()?;
    tauri::async_runtime::spawn_blocking(move || written(&path, &bytes))
        .await?
        .map(Some)
}

/// The path the user chose in `dialog`, `None` when they closed it.
async fn ask<R: Runtime>(dialog: FileDialogBuilder<R>) -> anyhow::Result<Option<FilePath>> {
    let (answer, chosen) = oneshot::channel();
    dialog.save_file(move |path| {
        // The page that asked may be gone: nobody waits for the path then.
        drop(answer.send(path));
    });
    chosen.await.context("the dialog went away")
}

/// Writes `bytes` at `path` and answers it as text. A file already there is
/// replaced whole: the system's dialog asked the user first.
fn written(path: &Path, bytes: &[u8]) -> anyhow::Result<String> {
    let text = path.to_str().context("the path is not Unicode text")?;
    jarvis_storage::write_atomic(path, bytes)?;
    Ok(text.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\nimage";

    #[test]
    fn only_a_png_or_a_jpeg_is_saved() {
        assert_eq!(Kind::of(PNG), Some(Kind::Png));
        assert_eq!(Kind::of(b"\xff\xd8\xff\xe0"), Some(Kind::Jpeg));
        for refused in [&b""[..], b"MZ\x90", b"#!/bin/sh", b"GIF89a"] {
            assert_eq!(Kind::of(refused), None, "{refused:?}");
        }
    }

    #[test]
    fn a_file_the_user_chose_to_replace_is_replaced_whole() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("image.png");
        std::fs::write(&path, "an older and much longer image").unwrap();
        assert_eq!(written(&path, PNG).unwrap(), path.to_str().unwrap());
        assert_eq!(std::fs::read(&path).unwrap(), PNG);
    }

    #[test]
    fn an_image_that_cannot_be_written_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        assert!(written(&dir.path().join("gone").join("image.png"), PNG).is_err());
    }
}
