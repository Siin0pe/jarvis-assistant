//! A move that only changes a name's case (ADR-0092). On a system that
//! ignores case, canonicalization gives the existing name as the disk has
//! it, so the target comes back as the source: the tool would get the old
//! name twice and refuse.

use std::ffi::OsStr;
use std::path::Path;

use serde_json::Value;

/// The pointers of a move's source and target.
const FROM: &str = "/from";
const TO: &str = "/to";

/// Gives the canonical target the name the call wrote, when source and target
/// are one canonical path and the written name differs from it, and from the
/// written source's, by its case. The folder stays the canonical one, which
/// rule 1 judged: it compares names whatever their case. `arguments` are as
/// the call sent them.
pub(super) fn keep_new_case(arguments: &Value, canonical: &mut [(&String, String)]) {
    let Some(new) = written_name(arguments, TO) else {
        return;
    };
    // The same name written twice asks for no new case.
    if written_name(arguments, FROM) == Some(new) {
        return;
    }
    let (Some(from), Some(to)) = (path_at(canonical, FROM), path_at(canonical, TO)) else {
        return;
    };
    let Some(old) = Path::new(to).file_name().and_then(OsStr::to_str) else {
        return;
    };
    if from != to || old.to_lowercase() != new.to_lowercase() {
        return;
    }
    let Some(renamed) = Path::new(to)
        .with_file_name(new)
        .to_str()
        .map(str::to_owned)
    else {
        return;
    };
    if let Some((_, path)) = canonical
        .iter_mut()
        .find(|(pointer, _)| pointer.as_str() == TO)
    {
        *path = renamed;
    }
}

/// The last name of the path argument at `pointer`, as the call wrote it.
fn written_name<'a>(arguments: &'a Value, pointer: &str) -> Option<&'a str> {
    Path::new(arguments.pointer(pointer)?.as_str()?)
        .file_name()?
        .to_str()
}

/// The canonical path of the argument at `wanted`.
fn path_at<'a>(canonical: &'a [(&String, String)], wanted: &str) -> Option<&'a str> {
    canonical
        .iter()
        .find(|(pointer, _)| pointer.as_str() == wanted)
        .map(|(_, path)| path.as_str())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{FROM, Path, TO, keep_new_case};

    /// `name` in a folder, in this system's spelling.
    fn inside(name: &str) -> String {
        Path::new("/d").join(name).to_string_lossy().into_owned()
    }

    /// The target the tool gets for a move written `from` to `to`, which the
    /// resolver reads as `source` and `target`.
    fn target(from: &str, to: &str, source: &str, target: &str) -> String {
        let pointers = [FROM.to_owned(), TO.to_owned()];
        let arguments = json!({ "from": inside(from), "to": inside(to) });
        let mut canonical = [
            (&pointers[0], inside(source)),
            (&pointers[1], inside(target)),
        ];
        keep_new_case(&arguments, &mut canonical);
        let [(_, kept), (_, given)] = canonical;
        assert_eq!(kept, inside(source), "the source never changes");
        given
    }

    #[test]
    fn a_move_onto_itself_takes_the_case_written_for_the_target() {
        for (from, to, disk) in [
            ("report.txt", "Report.txt", "report.txt"),
            ("Photos", "photos", "Photos"),
            ("été.txt", "Été.txt", "été.txt"),
        ] {
            assert_eq!(target(from, to, disk, disk), inside(to), "{from} to {to}");
        }
    }

    #[test]
    fn two_distinct_paths_keep_the_canonical_target() {
        assert_eq!(
            target("other.txt", "Report.txt", "other.txt", "report.txt"),
            inside("report.txt")
        );
    }

    #[test]
    fn a_name_that_differs_by_more_than_case_keeps_the_canonical_target() {
        // A link written as the target resolves to the source.
        assert_eq!(
            target("report.txt", "shortcut", "report.txt", "report.txt"),
            inside("report.txt")
        );
    }

    #[test]
    fn the_same_name_written_twice_keeps_the_disk_spelling() {
        assert_eq!(
            target("report.txt", "report.txt", "Report.txt", "Report.txt"),
            inside("Report.txt")
        );
    }
}
