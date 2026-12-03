//! Build-time check: every field the protocol serializes is `camelCase`.
//!
//! The HUD's TypeScript is generated from the serde attributes (ADR-0006),
//! so a type that forgets `#[serde(rename_all = "camelCase")]` would leak a
//! `snake_case` field into JSON and TypeScript. This script reads the
//! crate's sources and fails the build when a type deriving `Serialize` has a
//! field whose name on the wire contains an underscore.

use std::error::Error;
use std::fs;
use std::path::Path;

use syn::punctuated::Punctuated;
use syn::{Attribute, Fields, Item, Meta, Token};

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo::rerun-if-changed=src");
    println!("cargo::rerun-if-changed=build.rs");
    let mut problems = Vec::new();
    visit(Path::new("src"), &mut problems)?;
    if problems.is_empty() {
        return Ok(());
    }
    report(&problems);
    Err(format!(
        "{} snake_case field(s) in serialized protocol types, listed in the warnings above: \
         add #[serde(rename_all = \"camelCase\")] (structs) or \
         #[serde(rename_all_fields = \"camelCase\")] (enums)",
        problems.len()
    )
    .into())
}

#[allow(
    clippy::print_stdout,
    reason = "a build script reports to Cargo through `cargo::warning` lines on stdout"
)]
fn report(problems: &[String]) {
    for problem in problems {
        println!("cargo::warning={problem}");
    }
}

fn visit(dir: &Path, problems: &mut Vec<String>) -> Result<(), Box<dyn Error>> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            visit(&path, problems)?;
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            let file = syn::parse_file(&fs::read_to_string(&path)?)?;
            check_items(&path, &file.items, problems)?;
        }
    }
    Ok(())
}

fn check_items(path: &Path, items: &[Item], problems: &mut Vec<String>) -> syn::Result<()> {
    for item in items {
        match item {
            Item::Struct(item) if derives_serialize(&item.attrs)? => {
                let renamed = is_camel_case(&item.attrs, "rename_all")?;
                check_fields(
                    path,
                    &item.ident.to_string(),
                    &item.fields,
                    renamed,
                    problems,
                )?;
            }
            Item::Enum(item) if derives_serialize(&item.attrs)? => {
                let renamed = is_camel_case(&item.attrs, "rename_all_fields")?;
                for variant in &item.variants {
                    let variant_renamed = renamed || is_camel_case(&variant.attrs, "rename_all")?;
                    let name = format!("{}::{}", item.ident, variant.ident);
                    check_fields(path, &name, &variant.fields, variant_renamed, problems)?;
                }
            }
            // Inline modules, except unit tests: their types are not sent.
            Item::Mod(module) if module.ident != "tests" => {
                if let Some((_, items)) = &module.content {
                    check_items(path, items, problems)?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn check_fields(
    path: &Path,
    type_name: &str,
    fields: &Fields,
    renamed: bool,
    problems: &mut Vec<String>,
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
            problems.push(format!(
                "{}: {type_name}.{name} is \"{wire}\" on the wire",
                path.display()
            ));
        }
    }
    Ok(())
}

fn derives_serialize(attrs: &[Attribute]) -> syn::Result<bool> {
    for attr in attrs.iter().filter(|attr| attr.path().is_ident("derive")) {
        let paths = attr.parse_args_with(Punctuated::<syn::Path, Token![,]>::parse_terminated)?;
        if paths
            .iter()
            .any(|path| path.segments.last().is_some_and(|s| s.ident == "Serialize"))
        {
            return Ok(true);
        }
    }
    Ok(false)
}

fn is_camel_case(attrs: &[Attribute], key: &str) -> syn::Result<bool> {
    Ok(serde_value(attrs, key)?.as_deref() == Some("camelCase"))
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
