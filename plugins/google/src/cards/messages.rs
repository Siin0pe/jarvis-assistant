//! The messages of Google's cards, read from the crate's catalogues
//! (ADR-0175): one function per message, its arguments the message's
//! variables. The turn's language is the caller's (ADR-0082).

use jarvis_protocol::{Lang, MessageArgs};

use crate::texts;

/// A value a message's variable takes.
trait Variable<'a> {
    fn put(self, args: MessageArgs<'a>, name: &'a str) -> MessageArgs<'a>;
}

impl<'a> Variable<'a> for &'a str {
    fn put(self, args: MessageArgs<'a>, name: &'a str) -> MessageArgs<'a> {
        args.text(name, self)
    }
}

impl<'a> Variable<'a> for i64 {
    fn put(self, args: MessageArgs<'a>, name: &'a str) -> MessageArgs<'a> {
        args.number(name, self)
    }
}

/// Declares one function per message, and for the tests the list of them with
/// their variables.
macro_rules! messages {
    ($($name:ident($($arg:ident: $kind:ty),*) => $id:literal;)*) => {
        $(
            pub(super) fn $name(lang: Lang $(, $arg: $kind)*) -> String {
                let args = MessageArgs::new();
                $(let args = $arg.put(args, stringify!($arg));)*
                texts::say(lang, $id, &args)
            }
        )*

        #[cfg(test)]
        const DECLARED: &[(&str, &[(&str, &str)])] =
            &[$(($id, &[$((stringify!($arg), stringify!($kind))),*])),*];
    };
}

messages! {
    role_view() => "role-view";
    role_comment() => "role-comment";
    role_edit() => "role-edit";
    file_create() => "file-create";
    file_create_named(title: &str) => "file-create-named";
    file_type(mime: &str) => "file-type";
    file_copy_as(file: &str, title: &str) => "file-copy-as";
    file_copy(file: &str) => "file-copy";
    file_rename(file: &str, title: &str) => "file-rename";
    file_update(file: &str) => "file-update";
    file_new_name(title: &str) => "file-new-name";
    file_description_cleared() => "file-description-cleared";
    file_description(description: &str) => "file-description";
    file_starred() => "file-starred";
    file_unstarred() => "file-unstarred";
    file_share(file: &str, email: &str, role: &str) => "file-share";
    file_share_detail(file: &str, email: &str, role: &str) => "file-share-detail";
    file_trash(file: &str) => "file-trash";
    cells_clear(name: &str, ranges: &str, count: i64) => "cells-clear";
    rows_append(name: &str, range: &str, count: i64) => "rows-append";
    cells_write(name: &str, range: &str) => "cells-write";
    formulas_write(name: &str, range: &str, count: i64) => "formulas-write";
    cell_unchanged() => "cell-unchanged";
    cell_empty() => "cell-empty";
    replacement(find: &str, replace: &str) => "replacement";
    replacement_empty(find: &str) => "replacement-empty";
    doc_append(name: &str) => "doc-append";
    doc_replace(name: &str) => "doc-replace";
    slide_replace(name: &str) => "slide-replace";
    slide_add(name: &str) => "slide-add";
    slide_added_text(title: &str, text: &str) => "slide-added-text";
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::Catalogues;

    use super::*;

    /// Formatted from its own catalogue alone, so English cannot stand in for
    /// a message another language lacks.
    #[test]
    fn every_message_is_formatted_in_every_language() {
        for lang in Lang::ALL {
            let alone =
                Catalogues::parse([(Lang::En, texts::source(lang))]).expect("a valid catalogue");
            for (id, variables) in DECLARED {
                let args = variables
                    .iter()
                    .fold(MessageArgs::new(), |args, &(name, kind)| match kind {
                        "i64" => args.number(name, 2),
                        _ => args.text(name, "x"),
                    });
                let said = alone.format(Lang::En, id, &args);
                assert!(said.is_ok(), "{lang:?} {id}: {said:?}");
            }
        }
    }

    #[test]
    fn a_count_picks_the_words_of_each_language() {
        for (lang, count, said) in [
            (Lang::Fr, 1, "Ajouter une ligne à « Bilan » (plage A1)"),
            (Lang::Fr, 0, "Ajouter 0 lignes à « Bilan » (plage A1)"),
            (Lang::En, 3, "Add 3 rows to “Bilan” (range A1)"),
        ] {
            assert_eq!(rows_append(lang, "Bilan", "A1", count), said);
        }
    }
}
