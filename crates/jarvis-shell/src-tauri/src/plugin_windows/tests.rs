use std::fs;

use super::{
    CATALOGUE_MAX_BYTES, PAGE_CSP, PluginManifest, PluginWindows, StatusCode, header, respond,
};

/// A plugins' folder holding `jarvis.notes` in `notes/`, its window page in
/// `notes/window/`, a manifest beside it and a secret one level up.
fn folder() -> (tempfile::TempDir, PluginManifest) {
    let temp = tempfile::tempdir().unwrap();
    let notes = temp.path().join("notes");
    fs::create_dir_all(notes.join("window/lib")).unwrap();
    fs::write(notes.join("window/index.html"), "<p>notes</p>").unwrap();
    fs::write(notes.join("window/lib/app.js"), "void 0;").unwrap();
    fs::write(notes.join("jarvis-plugin.toml"), "[plugin]").unwrap();
    fs::write(temp.path().join("secret.txt"), "secret").unwrap();
    let manifest = PluginManifest::from_toml(
        "[plugin]\nid = \"jarvis.notes\"\nname = \"Notes\"\ndescription = \"D\"\n\
         version = \"0.1.0\"\napi = \"1\"\nicon = \"icon.svg\"\n[front.window]\npage = \"window/index.html\"\n",
    )
    .unwrap();
    (temp, manifest)
}

#[test]
fn a_window_serves_the_files_of_its_page_folder() {
    let (temp, manifest) = folder();
    let windows = PluginWindows::of(temp.path(), [("notes", &manifest)]);
    let page = windows.file("/jarvis.notes/index.html").unwrap();
    assert_eq!(fs::read_to_string(page).unwrap(), "<p>notes</p>");
    assert!(windows.file("/jarvis.notes/lib/app.js").is_some());
}

#[test]
fn a_window_serves_nothing_above_its_page_folder() {
    let (temp, manifest) = folder();
    let windows = PluginWindows::of(temp.path(), [("notes", &manifest)]);
    for path in [
        "/jarvis.notes/../jarvis-plugin.toml",
        "/jarvis.notes/../../secret.txt",
        "/jarvis.notes/..\\jarvis-plugin.toml",
        "/jarvis.notes/C:/Windows/win.ini",
        "/jarvis.notes//index.html",
        "/jarvis.notes/",
        "/jarvis.notes/missing.html",
        "/jarvis.other/index.html",
        "jarvis.notes/index.html",
    ] {
        assert_eq!(windows.file(path), None, "{path}");
    }
}

#[test]
fn a_plugin_without_a_window_is_not_served() {
    let (temp, _) = folder();
    let manifest = PluginManifest::from_toml(
        "[plugin]\nid = \"jarvis.notes\"\nname = \"Notes\"\ndescription = \"D\"\n\
         version = \"0.1.0\"\napi = \"1\"\n[engine]\nmcp = [{ name = \"m\", bin = \"jarvis-m\" }]\n",
    )
    .unwrap();
    let windows = PluginWindows::of(temp.path(), [("notes", &manifest)]);
    assert_eq!(windows.file("/jarvis.notes/index.html"), None);
}

#[test]
fn every_answer_carries_the_page_csp() {
    let (temp, manifest) = folder();
    let windows = PluginWindows::of(temp.path(), [("notes", &manifest)]);
    for (path, status) in [
        ("/jarvis.notes/index.html", StatusCode::OK),
        ("/jarvis.notes/../jarvis-plugin.toml", StatusCode::NOT_FOUND),
    ] {
        let response = respond(&windows, path);
        assert_eq!(response.status(), status, "{path}");
        assert_eq!(
            response.headers()[header::CONTENT_SECURITY_POLICY],
            PAGE_CSP,
            "{path}"
        );
    }
    let page = respond(&windows, "/jarvis.notes/index.html");
    assert_eq!(
        page.headers()[header::CONTENT_TYPE],
        "text/html; charset=utf-8"
    );
    // Read by the module scripts of a frame of opaque origin.
    assert_eq!(page.headers()[header::ACCESS_CONTROL_ALLOW_ORIGIN], "*");
    assert!(PAGE_CSP.contains("connect-src 'none'"));
}

fn texts(windows: &PluginWindows) -> (StatusCode, String) {
    let response = respond(windows, "/jarvis.notes/texts.js");
    let body = String::from_utf8(response.body().clone()).unwrap();
    (response.status(), body)
}

#[test]
fn a_page_is_given_its_plugins_catalogues_as_a_module() {
    let (temp, manifest) = folder();
    let catalogues = temp.path().join("notes/texts");
    fs::create_dir(&catalogues).unwrap();
    fs::write(catalogues.join("en.ftl"), "hi = Hello").unwrap();
    let windows = PluginWindows::of(temp.path(), [("notes", &manifest)]);
    // A language the plugin does not ship is left to the English fallback.
    assert_eq!(
        texts(&windows),
        (
            StatusCode::OK,
            "export default {\"en\":\"hi = Hello\"};\n".to_owned()
        )
    );
    fs::write(catalogues.join("fr.ftl"), "hi = Salut").unwrap();
    assert!(texts(&windows).1.contains("\"fr\":\"hi = Salut\""));
}

#[test]
fn a_refused_catalogue_is_not_served() {
    let (temp, manifest) = folder();
    let catalogues = temp.path().join("notes/texts");
    fs::create_dir(&catalogues).unwrap();
    fs::write(
        temp.path().join("notes/window/texts.js"),
        "export default {};",
    )
    .unwrap();
    let windows = PluginWindows::of(temp.path(), [("notes", &manifest)]);
    // No English, then past the bound, then not Fluent.
    assert_eq!(texts(&windows).0, StatusCode::NOT_FOUND);
    for bad in ["a".repeat(CATALOGUE_MAX_BYTES + 1), "broken = {".to_owned()] {
        fs::write(catalogues.join("en.ftl"), bad).unwrap();
        assert_eq!(texts(&windows).0, StatusCode::NOT_FOUND);
    }
}
