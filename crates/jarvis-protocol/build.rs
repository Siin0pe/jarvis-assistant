//! Build-time checks of the protocol's serde attributes: the build fails,
//! locally as in CI, when one of these AGENTS.md rules is broken.
//!
//! 1. **`camelCase` on the wire.** The HUD's TypeScript is generated from
//!    the serde attributes (ADR-0006), so a type that forgets
//!    `#[serde(rename_all = "camelCase")]` would leak a `snake_case` field
//!    into JSON and TypeScript.
//! 2. **`deny_unknown_fields` on every type read with named fields.** Input
//!    from the model, the webview, a plugin or a file is parsed into types
//!    that refuse a field they do not know (ADR-0007).
//! 3. **No `#[serde(default)]` outside the plugin manifest.** A default
//!    filled by serde lets a message that leaves a field out reset it
//!    silently: the defaults of a file are
//!    filled where it is read. The few fields where a missing key can only
//!    mean « nothing » are listed in [`DEFAULTS_ALLOWED`], each with its
//!    reason, and an entry that no longer matches a field fails the build.
//! 4. **No `Option` a command carries may be left out.** serde reads a
//!    missing `Option` as `None`, so every such field of `Command`, and of
//!    each type it reads, takes [`REQUIRED_OPTION`]: `null` stays accepted.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fs;
use std::path::Path;

use syn::punctuated::Punctuated;
use syn::{Attribute, Field, Fields, GenericArgument, Item, Meta, PathArguments, Token, Type};

/// The `deserialize_with` that refuses a missing key (`src/required.rs`).
const REQUIRED_OPTION: &str = "crate::required::option";

/// The type whose reading rule 4 starts from.
const COMMAND: &str = "Command";

/// The `#[serde(default)]` fields allowed outside the plugin manifest, as
/// `Type.field` or `Enum::Variant.field`, each with its reason.
const DEFAULTS_ALLOWED: &[(&str, &str)] = &[
    (
        "Command::PermissionDecide.rejected",
        "no call refused is the only meaning of a missing list",
    ),
    (
        "PluginNotice.spoken",
        "a plugin's message: a notice not asked to be spoken is shown only",
    ),
    (
        "PluginNotice.actions",
        "a plugin's message: no button is the only meaning of a missing list",
    ),
];

/// The plugin manifest, written by hand by a plugin's author: a key left
/// out means off or empty, and serde fills it.
fn is_plugin_manifest(path: &Path) -> bool {
    path.starts_with("src/plugin") || path == Path::new("src/plugin.rs")
}

/// What the checks found.
#[derive(Default)]
struct Findings {
    problems: Vec<String>,
    defaults_used: BTreeSet<String>,
    read_types: BTreeMap<String, ReadType>,
}

/// What rule 4 needs of a deserialized type.
#[derive(Default)]
struct ReadType {
    /// The types it is read from: its fields', or its `try_from` proxy.
    reads: BTreeSet<String>,
    /// The problem of each `Option` field that may be left out.
    omissible: Vec<String>,
}

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo::rerun-if-changed=src");
    println!("cargo::rerun-if-changed=build.rs");
    // The release workflow compiles the update channel in.
    println!("cargo::rerun-if-env-changed=JARVIS_UPDATE_CHANNEL");
    let mut findings = Findings::default();
    visit(Path::new("src"), &mut findings)?;
    for (field, _reason) in DEFAULTS_ALLOWED {
        if !findings.defaults_used.contains(*field) {
            findings.problems.push(format!(
                "build.rs: DEFAULTS_ALLOWED lists {field}, which has no #[serde(default)] any more: remove the entry"
            ));
        }
    }
    check_command_options(&mut findings);
    if findings.problems.is_empty() {
        return Ok(());
    }
    report(&findings.problems);
    Err(format!(
        "{} protocol serde rule(s) broken, listed in the warnings above (rules at the top of build.rs)",
        findings.problems.len()
    )
    .into())
}

fn report(problems: &[String]) {
    for problem in problems {
        println!("cargo::warning={problem}");
    }
}

fn visit(dir: &Path, findings: &mut Findings) -> Result<(), Box<dyn Error>> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            visit(&path, findings)?;
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            let file = syn::parse_file(&fs::read_to_string(&path)?)?;
            check_items(&path, &file.items, findings)?;
        }
    }
    Ok(())
}

fn check_items(path: &Path, items: &[Item], findings: &mut Findings) -> syn::Result<()> {
    for item in items {
        match item {
            Item::Struct(item) => {
                let name = item.ident.to_string();
                if derives(&item.attrs, "Serialize")? {
                    let renamed = is_camel_case(&item.attrs, "rename_all")?;
                    check_wire_names(path, &name, &item.fields, renamed, findings)?;
                }
                if derives(&item.attrs, "Deserialize")? {
                    let named = matches!(item.fields, Fields::Named(_));
                    check_deny_unknown(path, &name, &item.attrs, named, findings)?;
                    check_defaults(path, &name, &item.attrs, &item.fields, findings)?;
                    note_read(path, &name, &name, &item.attrs, &item.fields, findings)?;
                }
            }
            Item::Enum(item) => {
                let name = item.ident.to_string();
                if derives(&item.attrs, "Serialize")? {
                    let renamed = is_camel_case(&item.attrs, "rename_all_fields")?;
                    for variant in &item.variants {
                        let variant_renamed =
                            renamed || is_camel_case(&variant.attrs, "rename_all")?;
                        let variant_name = format!("{name}::{}", variant.ident);
                        check_wire_names(
                            path,
                            &variant_name,
                            &variant.fields,
                            variant_renamed,
                            findings,
                        )?;
                    }
                }
                if derives(&item.attrs, "Deserialize")? {
                    let named = item
                        .variants
                        .iter()
                        .any(|variant| matches!(variant.fields, Fields::Named(_)));
                    check_deny_unknown(path, &name, &item.attrs, named, findings)?;
                    for variant in &item.variants {
                        let variant_name = format!("{name}::{}", variant.ident);
                        check_defaults(
                            path,
                            &variant_name,
                            &variant.attrs,
                            &variant.fields,
                            findings,
                        )?;
                        note_read(
                            path,
                            &name,
                            &variant_name,
                            &item.attrs,
                            &variant.fields,
                            findings,
                        )?;
                    }
                }
            }
            // Inline modules, except unit tests: their types are not sent.
            Item::Mod(module) if module.ident != "tests" => {
                if let Some((_, items)) = &module.content {
                    check_items(path, items, findings)?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// Rule 1: no field named with an underscore on the wire.
fn check_wire_names(
    path: &Path,
    type_name: &str,
    fields: &Fields,
    renamed: bool,
    findings: &mut Findings,
) -> syn::Result<()> {
    for field in fields {
        let Some(ident) = &field.ident else {
            continue;
        };
        let name = ident.to_string();
        // An explicit `rename` wins over `rename_all`, so it is always checked.
        let wire = match serde_value(&field.attrs, "rename")? {
            Some(explicit) => explicit,
            None if renamed => continue,
            None => name.trim_start_matches("r#").to_owned(),
        };
        if wire.contains('_') {
            findings.problems.push(format!(
                "{}: {type_name}.{name} is \"{wire}\" on the wire: add #[serde(rename_all = \"camelCase\")] \
                 (structs) or #[serde(rename_all_fields = \"camelCase\")] (enums)",
                path.display()
            ));
        }
    }
    Ok(())
}

/// Rule 2: a type read with named fields refuses the fields it does not
/// know. A type read through another (`try_from`, `from`, `transparent`)
/// is checked there; an `untagged` enum tries each variant in turn.
fn check_deny_unknown(
    path: &Path,
    type_name: &str,
    attrs: &[Attribute],
    named_fields: bool,
    findings: &mut Findings,
) -> syn::Result<()> {
    let keys = serde_keys(attrs)?;
    let read_elsewhere = ["try_from", "from", "transparent", "untagged"]
        .iter()
        .any(|key| keys.contains(*key));
    if named_fields && !read_elsewhere && !keys.contains("deny_unknown_fields") {
        findings.problems.push(format!(
            "{}: {type_name} is deserialized without #[serde(deny_unknown_fields)]",
            path.display()
        ));
    }
    Ok(())
}

/// Rule 3: `#[serde(default)]` only in the plugin manifest or listed in
/// [`DEFAULTS_ALLOWED`].
fn check_defaults(
    path: &Path,
    type_name: &str,
    attrs: &[Attribute],
    fields: &Fields,
    findings: &mut Findings,
) -> syn::Result<()> {
    if is_plugin_manifest(path) {
        return Ok(());
    }
    if serde_keys(attrs)?.contains("default") {
        findings.problems.push(format!(
            "{}: {type_name} has #[serde(default)] on the whole type: fill the defaults where the file is read",
            path.display()
        ));
    }
    for field in fields {
        let Some(ident) = &field.ident else {
            continue;
        };
        if !serde_keys(&field.attrs)?.contains("default") {
            continue;
        }
        let name = format!("{type_name}.{ident}");
        if DEFAULTS_ALLOWED.iter().any(|(allowed, _)| *allowed == name) {
            findings.defaults_used.insert(name);
        } else {
            findings.problems.push(format!(
                "{}: {name} has #[serde(default)]: fill the defaults where the file is read, \
                 or list the field in DEFAULTS_ALLOWED with its reason",
                path.display()
            ));
        }
    }
    Ok(())
}

/// Records, for rule 4, what `type_name` reads and which of the `Option`
/// fields of `shown_name` (the type, or one of its variants) may be left out.
fn note_read(
    path: &Path,
    type_name: &str,
    shown_name: &str,
    attrs: &[Attribute],
    fields: &Fields,
    findings: &mut Findings,
) -> syn::Result<()> {
    let read = findings.read_types.entry(type_name.to_owned()).or_default();
    for key in ["try_from", "from"] {
        if let Some(proxy) = serde_value(attrs, key)? {
            type_names(&syn::parse_str(&proxy)?, &mut read.reads);
        }
    }
    for field in fields {
        type_names(&field.ty, &mut read.reads);
        if is_option(field)
            && serde_value(&field.attrs, "deserialize_with")?.as_deref() != Some(REQUIRED_OPTION)
        {
            let name = field
                .ident
                .as_ref()
                .map(ToString::to_string)
                .unwrap_or_default();
            read.omissible.push(format!(
                "{}: {shown_name}.{name} is an Option a command reads, so a missing key is None: \
                 add #[serde(deserialize_with = \"{REQUIRED_OPTION}\")]",
                path.display()
            ));
        }
    }
    Ok(())
}

/// Rule 4: every type `Command` reads, itself included.
fn check_command_options(findings: &mut Findings) {
    if !findings.read_types.contains_key(COMMAND) {
        findings.problems.push(format!(
            "build.rs: no deserialized type named {COMMAND}: the Option fields of commands are not checked"
        ));
    }
    let mut pending = vec![COMMAND.to_owned()];
    while let Some(name) = pending.pop() {
        // Removed once seen, so a type is walked once. A type with no entry is
        // another crate's, or is read by a hand-written `Deserialize`.
        if let Some(read) = findings.read_types.remove(&name) {
            findings.problems.extend(read.omissible);
            pending.extend(read.reads);
        }
    }
}

/// The names in `ty`, those of its generic arguments included.
fn type_names(ty: &Type, names: &mut BTreeSet<String>) {
    match ty {
        Type::Path(path) => {
            for segment in &path.path.segments {
                names.insert(segment.ident.to_string());
                if let PathArguments::AngleBracketed(arguments) = &segment.arguments {
                    for argument in &arguments.args {
                        if let GenericArgument::Type(inner) = argument {
                            type_names(inner, names);
                        }
                    }
                }
            }
        }
        Type::Array(array) => type_names(&array.elem, names),
        Type::Tuple(tuple) => {
            for inner in &tuple.elems {
                type_names(inner, names);
            }
        }
        _ => {}
    }
}

fn is_option(field: &Field) -> bool {
    matches!(&field.ty, Type::Path(path)
        if path.path.segments.last().is_some_and(|segment| segment.ident == "Option"))
}

fn derives(attrs: &[Attribute], name: &str) -> syn::Result<bool> {
    for attr in attrs.iter().filter(|attr| attr.path().is_ident("derive")) {
        let paths = attr.parse_args_with(Punctuated::<syn::Path, Token![,]>::parse_terminated)?;
        if paths
            .iter()
            .any(|path| path.segments.last().is_some_and(|s| s.ident == name))
        {
            return Ok(true);
        }
    }
    Ok(false)
}

fn is_camel_case(attrs: &[Attribute], key: &str) -> syn::Result<bool> {
    Ok(serde_value(attrs, key)?.as_deref() == Some("camelCase"))
}

/// The keys of the `#[serde(...)]` attributes: `default` in both
/// `default` and `default = "path"`.
fn serde_keys(attrs: &[Attribute]) -> syn::Result<BTreeSet<String>> {
    let mut keys = BTreeSet::new();
    for attr in attrs.iter().filter(|attr| attr.path().is_ident("serde")) {
        let metas = attr.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)?;
        for meta in metas {
            if let Some(ident) = meta.path().get_ident() {
                keys.insert(ident.to_string());
            }
        }
    }
    Ok(keys)
}

/// The string value of `key` in the `#[serde(...)]` attributes, if any.
fn serde_value(attrs: &[Attribute], key: &str) -> syn::Result<Option<String>> {
    for attr in attrs.iter().filter(|attr| attr.path().is_ident("serde")) {
        let metas = attr.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)?;
        for meta in metas {
            if let Meta::NameValue(pair) = meta
                && pair.path.is_ident(key)
                && let syn::Expr::Lit(syn::ExprLit {
                    lit: syn::Lit::Str(value),
                    ..
                }) = pair.value
            {
                return Ok(Some(value.value()));
            }
        }
    }
    Ok(None)
}
