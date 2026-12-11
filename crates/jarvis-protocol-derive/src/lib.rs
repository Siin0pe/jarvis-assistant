//! `#[derive(WireName)]`: an enum's variant names as serde writes them, read
//! from the enum's own `#[serde]` attributes, so a name lives in one place
//! (JAR-312). No crate does it: `serde_variant` serializes the value and
//! fails on an internally tagged enum, which serde writes as a struct
//! (`serialize_struct`), and `strum` or `enuminfo` read attributes of their
//! own, a second copy of each name.
//!
//! The derive reads `#[serde(rename = "…")]` on a variant and
//! `#[serde(rename_all = "snake_case")]` or `"camelCase"` on the enum, the
//! rules the protocol uses; any other rule, or a `rename` split into `serialize` and
//! `deserialize`, fails the build rather than guess. It writes, on the enum:
//!
//! - `#[wire_name(get = "name")]`: `pub const fn name(&self) -> &'static str`;
//! - `#[wire_name(from = "from_name")]`, for an enum whose variants carry no
//!   data: `pub fn from_name(name: &str) -> Option<Self>`;
//! - `#[wire_name(all = "ALL")]`, for the same kind of enum: `pub const ALL:
//!   [Self; N]`, every variant in the order written, so no list of them is
//!   written by hand.
//!
//! # Example
//!
//! ```
//! use jarvis_protocol_derive::WireName;
//! use serde::Serialize;
//!
//! #[derive(Clone, Copy, Debug, PartialEq, Serialize, WireName)]
//! #[serde(rename_all = "snake_case")]
//! #[wire_name(get = "as_str", from = "from_name", all = "ALL")]
//! enum Kind {
//!     LongRequest,
//!     #[serde(rename = "pref")]
//!     Preference,
//! }
//!
//! assert_eq!(Kind::LongRequest.as_str(), "long_request");
//! assert_eq!(Kind::from_name("pref"), Some(Kind::Preference));
//! assert_eq!(Kind::ALL, [Kind::LongRequest, Kind::Preference]);
//! assert_eq!(serde_json::to_value(Kind::Preference).unwrap(), "pref");
//! ```

#![forbid(unsafe_code)]

use proc_macro::TokenStream;
use proc_macro2::Span;
use quote::quote;
use syn::{
    Attribute, Data, DeriveInput, Error, Expr, ExprLit, Ident, Lit, LitStr, Meta, Result, Token,
    parse_macro_input, punctuated::Punctuated,
};

/// Writes the wire name methods an enum's `#[wire_name]` asks for, from its
/// `#[serde]` attributes. See the crate's documentation.
#[proc_macro_derive(WireName, attributes(wire_name))]
pub fn derive_wire_name(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    expand(&input)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

/// What `#[wire_name(...)]` asks for.
struct Wanted {
    get: Option<Ident>,
    from: Option<Ident>,
    all: Option<Ident>,
}

fn expand(input: &DeriveInput) -> Result<proc_macro2::TokenStream> {
    let Data::Enum(data) = &input.data else {
        return Err(Error::new_spanned(
            input,
            "WireName derives only on an enum",
        ));
    };
    let wanted = wanted(&input.attrs)?;
    if wanted.get.is_none() && wanted.from.is_none() && wanted.all.is_none() {
        return Err(Error::new_spanned(
            input,
            "name what to write: #[wire_name(get = \"…\")], from = \"…\" or all = \"…\"",
        ));
    }
    let rule = rename_all(&input.attrs)?;
    let mut variants = Vec::with_capacity(data.variants.len());
    for variant in &data.variants {
        let name = match rename(&variant.attrs)? {
            Some(name) => name,
            None => rule.apply(&variant.ident.to_string()),
        };
        variants.push((
            &variant.ident,
            &variant.fields,
            LitStr::new(&name, Span::call_site()),
        ));
    }

    let ty = &input.ident;
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();
    let get = wanted.get.map(|get| {
        let arms = variants
            .iter()
            .map(|(ident, _, name)| quote! { Self::#ident { .. } => #name, });
        quote! {
            /// The variant's name as serde writes it.
            #[must_use]
            pub const fn #get(&self) -> &'static str {
                match self { #(#arms)* }
            }
        }
    });
    let unit_only = |what: &str| -> Result<()> {
        match variants.iter().find(|(_, fields, _)| !fields.is_empty()) {
            Some((ident, ..)) => Err(Error::new_spanned(
                ident,
                format!("`{what}` needs variants without data: this one has fields"),
            )),
            None => Ok(()),
        }
    };
    let all = match wanted.all {
        None => None,
        Some(all) => {
            unit_only("all")?;
            let count = variants.len();
            let each = variants.iter().map(|(ident, ..)| quote! { Self::#ident });
            Some(quote! {
                /// Every variant, in the order the enum writes them.
                pub const #all: [Self; #count] = [#(#each),*];
            })
        }
    };
    let from = match wanted.from {
        None => None,
        Some(from) => {
            unit_only("from")?;
            let arms = variants
                .iter()
                .map(|(ident, _, name)| quote! { #name => Some(Self::#ident), });
            Some(quote! {
                /// The variant serde writes as `name`; `None` for any other text.
                #[must_use]
                pub fn #from(name: &str) -> Option<Self> {
                    match name { #(#arms)* _ => None }
                }
            })
        }
    };
    Ok(quote! {
        impl #impl_generics #ty #ty_generics #where_clause {
            #all
            #get
            #from
        }
    })
}

/// The methods `#[wire_name(get = "…", from = "…")]` names.
fn wanted(attrs: &[Attribute]) -> Result<Wanted> {
    let mut wanted = Wanted {
        get: None,
        from: None,
        all: None,
    };
    for attr in attrs
        .iter()
        .filter(|attr| attr.path().is_ident("wire_name"))
    {
        attr.parse_nested_meta(|meta| {
            let value: LitStr = meta.value()?.parse()?;
            let ident = value.parse::<Ident>()?;
            if meta.path.is_ident("get") {
                wanted.get = Some(ident);
            } else if meta.path.is_ident("from") {
                wanted.from = Some(ident);
            } else if meta.path.is_ident("all") {
                wanted.all = Some(ident);
            } else {
                return Err(meta.error("expected `get`, `from` or `all`"));
            }
            Ok(())
        })?;
    }
    Ok(wanted)
}

/// How the enum's `rename_all` turns a variant's name into its wire name.
#[derive(Clone, Copy)]
enum Rule {
    /// No `rename_all`: the name as written.
    Unchanged,
    /// `snake_case`.
    Snake,
    /// `camelCase`.
    Camel,
}

impl Rule {
    /// `name`, a variant's identifier, as serde writes it under this rule.
    fn apply(self, name: &str) -> String {
        match self {
            Self::Unchanged => name.to_owned(),
            Self::Snake => snake(name),
            Self::Camel => camel(name),
        }
    }
}

/// The enum's `rename_all`; any rule but `snake_case` and `camelCase` is
/// refused, as this derive would not write the same names.
fn rename_all(attrs: &[Attribute]) -> Result<Rule> {
    let mut rule = Rule::Unchanged;
    for (path, value) in serde_pairs(attrs)? {
        if path == "rename_all" {
            rule = match value.value().as_str() {
                "snake_case" => Rule::Snake,
                "camelCase" => Rule::Camel,
                _ => {
                    return Err(Error::new_spanned(
                        value,
                        "WireName knows rename_all = \"snake_case\" and \"camelCase\" only",
                    ));
                }
            };
        }
    }
    Ok(rule)
}

/// A variant's `#[serde(rename = "…")]`.
fn rename(attrs: &[Attribute]) -> Result<Option<String>> {
    Ok(serde_pairs(attrs)?
        .into_iter()
        .find(|(path, _)| path == "rename")
        .map(|(_, value)| value.value()))
}

/// The `key = "value"` pairs of `#[serde(...)]` attributes; flags such as
/// `deny_unknown_fields` are skipped, and a `rename(...)` list is refused.
fn serde_pairs(attrs: &[Attribute]) -> Result<Vec<(String, LitStr)>> {
    let mut pairs = Vec::new();
    for attr in attrs.iter().filter(|attr| attr.path().is_ident("serde")) {
        let nested = attr.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)?;
        for meta in nested {
            match meta {
                Meta::NameValue(pair) => {
                    if let Expr::Lit(ExprLit {
                        lit: Lit::Str(value),
                        ..
                    }) = pair.value
                    {
                        let path = pair
                            .path
                            .get_ident()
                            .map(ToString::to_string)
                            .unwrap_or_default();
                        pairs.push((path, value));
                    }
                }
                Meta::List(list)
                    if list.path.is_ident("rename") || list.path.is_ident("rename_all") =>
                {
                    return Err(Error::new_spanned(
                        list,
                        "WireName reads one name: split serialize and deserialize names are refused",
                    ));
                }
                Meta::Path(_) | Meta::List(_) => {}
            }
        }
    }
    Ok(pairs)
}

/// `name` in `snake_case`, as serde's `RenameRule::SnakeCase` writes a
/// variant (`serde_derive` 1.0.230, `internals/case.rs`): an `_` before each
/// upper case letter but the first, then lower case.
fn snake(name: &str) -> String {
    let mut snake = String::with_capacity(name.len() + 4);
    for (index, ch) in name.char_indices() {
        if index > 0 && ch.is_uppercase() {
            snake.push('_');
        }
        snake.push(ch.to_ascii_lowercase());
    }
    snake
}

/// `name` in `camelCase`, as serde's `RenameRule::CamelCase` writes a
/// variant (`serde_derive` 1.0.230, `internals/case.rs`): its first letter in
/// lower case.
fn camel(name: &str) -> String {
    let mut chars = name.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_ascii_lowercase().to_string() + chars.as_str()
    })
}

#[cfg(test)]
mod tests {
    use super::{camel, snake};

    #[test]
    fn camel_case_follows_serde() {
        assert_eq!(camel("Welcome"), "welcome");
        assert_eq!(camel("LongRequest"), "longRequest");
    }

    #[test]
    fn snake_case_follows_serde() {
        assert_eq!(snake("Request"), "request");
        assert_eq!(snake("LongRequest"), "long_request");
        assert_eq!(snake("Fr"), "fr");
        assert_eq!(snake("NoDevice"), "no_device");
    }
}
