//! Names of models and files that work on every system: what a model id
//! (its folder) and a file name inside it may be.

/// Names Windows keeps for devices, whatever the extension (`nul.txt`
/// too), compared without case.
const RESERVED_NAMES: [&str; 22] = [
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// The letters a portable name may hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Letters {
    /// Lowercase only: a model id, which names a folder.
    Lowercase,
    /// Uppercase too: a file name inside a model's folder.
    AnyCase,
}

/// Whether `name` is a file or folder name on every system: ASCII
/// `letters`, digits, `.`, `_` and `-`, starting with a letter or a digit
/// (no separator, no `..`, no hidden file), not ending with `.` (Windows
/// drops it), and not a device name.
pub(super) fn portable_name(name: &str, letters: Letters) -> bool {
    let letter = |b: u8| {
        b.is_ascii_lowercase()
            || b.is_ascii_digit()
            || (letters == Letters::AnyCase && b.is_ascii_uppercase())
    };
    let mut bytes = name.bytes();
    let stem = name
        .split_once('.')
        .map_or(name, |(stem, _)| stem)
        .to_ascii_lowercase();
    bytes.next().is_some_and(letter)
        && bytes.all(|b| letter(b) || matches!(b, b'.' | b'_' | b'-'))
        && !name.ends_with('.')
        && !RESERVED_NAMES.contains(&stem.as_str())
}

#[cfg(test)]
mod tests {
    use super::{Letters, portable_name};

    #[test]
    fn a_portable_name_is_ascii_letters_digits_and_a_few_signs() {
        assert!(portable_name("whisper-small_v2.onnx", Letters::Lowercase));
        assert!(portable_name("Model.GGUF", Letters::AnyCase));
        assert!(!portable_name("Model.GGUF", Letters::Lowercase));
        for name in [
            "",
            ".hidden",
            "-dash",
            "a/b",
            "a\\b",
            "trailing.",
            "caf\u{e9}.onnx",
        ] {
            assert!(!portable_name(name, Letters::AnyCase), "{name:?}");
        }
    }

    #[test]
    fn a_device_name_is_refused_whatever_its_case_and_extension() {
        for name in ["con", "NUL.txt", "com1.onnx", "Lpt9"] {
            assert!(!portable_name(name, Letters::AnyCase), "{name:?}");
        }
        assert!(portable_name("console", Letters::Lowercase));
    }
}
