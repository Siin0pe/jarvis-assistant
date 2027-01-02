//! The exercises and their separate correction: the structure the model
//! fills, laid out as two documents of the same template, the correction
//! written beside the exercises.

use std::path::Path;

use jarvis_protocol::Lang;
use serde::Deserialize;
use tokio_util::sync::CancellationToken;

use crate::document::{CodeExample, Document, Format, Labels, Part};
use crate::error::StudyError;
use crate::output;
use crate::sheet::{self, Budget, ExampleArgs, check_count, checked_title, paragraphs};

/// The most text each of the two documents may hold: 32 KiB, proposed, the
/// revision sheet's limit.
pub const MAX_EXERCISES_BYTES: usize = 32 * 1024;

/// The most exercises one call writes: 20, proposed, a session's worth.
pub const MAX_EXERCISES: usize = 20;

/// The arguments of `study.write_exercises`, from the model.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ExercisesArgs {
    /// The exercises' file; the correction goes beside it.
    pub(crate) path: String,
    /// The format of both files, PDF when the model gives none.
    #[serde(default)]
    pub(crate) format: Format,
    /// Whether the exercises open once written.
    #[serde(default = "sheet::opens")]
    pub(crate) open: bool,
    /// The language of the labels the plugin adds.
    pub(crate) language: Lang,
    /// The exercises' title.
    pub(crate) title: String,
    /// The course they come from.
    #[serde(default)]
    pub(crate) course: Option<String>,
    /// The exercises, in any order: they are grouped by level.
    pub(crate) exercises: Vec<ExerciseArgs>,
}

/// One exercise, from the model.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ExerciseArgs {
    /// How hard it is.
    level: Level,
    /// What to do, from the course.
    statement: String,
    /// Code the statement gives.
    #[serde(default)]
    code: Option<String>,
    /// The language of both codes.
    #[serde(default)]
    code_language: Option<String>,
    /// The worked answer.
    answer: String,
    /// The answer's code.
    #[serde(default)]
    answer_code: Option<String>,
    /// The course's pages it comes from.
    #[serde(default)]
    pages: Option<String>,
}

/// How hard an exercise is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Level {
    /// A direct question on the course.
    Easy,
    /// A question that combines two notions.
    Medium,
    /// A problem to solve.
    Hard,
}

impl Level {
    /// The levels, the easiest first.
    const ALL: [Self; 3] = [Self::Easy, Self::Medium, Self::Hard];

    /// The level's place in the labels.
    const fn index(self) -> usize {
        match self {
            Self::Easy => 0,
            Self::Medium => 1,
            Self::Hard => 2,
        }
    }
}

impl ExercisesArgs {
    /// The exercises and their correction as two documents.
    ///
    /// # Errors
    ///
    /// [`StudyError::Invalid`] when the title is empty, when
    /// there is no exercise or more than [`MAX_EXERCISES`], when a statement
    /// or an answer is empty, or when a document is past
    /// [`MAX_EXERCISES_BYTES`].
    pub(crate) fn documents(&self) -> Result<(Document, Document), StudyError> {
        let language = self.language;
        let labels = Labels::new(language);
        let title = checked_title(&self.title, "exercises")?;
        if self.exercises.is_empty() {
            return Err(StudyError::Invalid(
                "no exercise: missing at least one, with its level, statement and answer"
                    .to_owned(),
            ));
        }
        check_count(self.exercises.len(), MAX_EXERCISES, "exercises")?;
        let mut questions = Budget::new("exercises", MAX_EXERCISES_BYTES);
        let mut answers = Budget::new("correction", MAX_EXERCISES_BYTES);
        // Each document shows the title.
        questions.take(&title)?;
        answers.take(&title)?;
        let course = questions.optional(self.course.as_deref())?;
        let mut exercise_parts = Vec::new();
        let mut answer_parts = Vec::new();
        let mut number = 0;
        for level in Level::ALL {
            let mut first = true;
            for exercise in self
                .exercises
                .iter()
                .filter(|exercise| exercise.level == level)
            {
                number += 1;
                if first {
                    exercise_parts.push(Part::Heading(labels.levels[level.index()].clone()));
                    first = false;
                }
                let name = format!("{} {number}", labels.exercise);
                exercise.statement_parts(
                    &name,
                    &mut questions,
                    &labels.source,
                    &mut exercise_parts,
                )?;
                exercise.answer_parts(name, &mut answers, &mut answer_parts)?;
            }
        }
        let exercises = Document {
            kind: labels.exercises,
            title: title.clone(),
            course: course.clone(),
            language,
            parts: exercise_parts,
        };
        let correction = Document {
            kind: labels.correction,
            title,
            course,
            language,
            parts: answer_parts,
        };
        Ok((exercises, correction))
    }
}

impl ExerciseArgs {
    /// Appends the exercise's heading, statement, code and source.
    fn statement_parts(
        &self,
        name: &str,
        budget: &mut Budget,
        source_label: &str,
        parts: &mut Vec<Part>,
    ) -> Result<(), StudyError> {
        let statement = budget
            .optional(Some(self.statement.as_str()))?
            .ok_or_else(|| StudyError::Invalid(format!("{name} has no statement")))?;
        // A copy: `answer_parts` takes the name after this.
        parts.push(Part::Subheading(name.to_owned()));
        parts.extend(paragraphs(&statement));
        if let Some(code) = self.code_example(budget, self.code.as_deref())? {
            parts.push(Part::Code(code));
        }
        if let Some(pages) = budget.optional(self.pages.as_deref())? {
            parts.push(Part::Source(format!("{source_label}{pages}")));
        }
        Ok(())
    }

    /// Appends the exercise's heading, answer and answer code.
    fn answer_parts(
        &self,
        name: String,
        budget: &mut Budget,
        parts: &mut Vec<Part>,
    ) -> Result<(), StudyError> {
        let answer = budget.optional(Some(self.answer.as_str()))?;
        let code = self.code_example(budget, self.answer_code.as_deref())?;
        if answer.is_none() && code.is_none() {
            return Err(StudyError::Invalid(format!("{name} has no answer")));
        }
        parts.push(Part::Subheading(name));
        if let Some(answer) = answer {
            parts.extend(paragraphs(&answer));
        }
        if let Some(code) = code {
            parts.push(Part::Code(code));
        }
        Ok(())
    }

    /// `code` as an example in the exercise's language.
    fn code_example(
        &self,
        budget: &mut Budget,
        code: Option<&str>,
    ) -> Result<Option<CodeExample>, StudyError> {
        let Some(code) = code else {
            return Ok(None);
        };
        // Copies: the exercise, borrowed here, keeps its code, and its language
        // serves both the statement and the answer.
        budget.example(&ExampleArgs {
            code: code.to_owned(),
            code_language: self.code_language.clone(),
            caption: None,
        })
    }
}

/// Writes the exercises at `path` and their correction beside it, named
/// `<stem><suffix>.<extension>`, both in `format`.
///
/// Both documents are checked before either file is written. Neither
/// replaces a file. The correction is written first. When the exercises then
/// fail, that new correction is removed, so the same call can be tried again.
/// A cancel before the first write writes nothing; once it is written the call
/// goes on to the exercises.
///
/// # Errors
///
/// The errors of [`ExercisesArgs::documents`], [`StudyError::Invalid`] when
/// the path does not suit the format, [`StudyError::Cancelled`] when the call
/// is cancelled before the first file is written,
/// [`StudyError::FileExists`] when one of the two paths is taken,
/// [`StudyError::Save`] when one of them cannot be written,
/// [`StudyError::Partial`] when the exercises cannot be written and the new
/// correction cannot be removed, and the errors of [`output::write_new`].
pub(crate) fn write(
    args: &ExercisesArgs,
    cancel: &CancellationToken,
) -> Result<String, StudyError> {
    let (exercises, correction) = args.documents()?;
    args.format.check_path(&args.path)?;
    let suffix = Labels::new(correction.language).correction_suffix;
    let correction_path = correction_path(&args.path, &suffix)?;
    if cancel.is_cancelled() {
        return Err(StudyError::Cancelled);
    }
    output::write_new(&correction_path, args.format, &correction)?;
    let Err(error) = output::write_new(&args.path, args.format, &exercises) else {
        return Ok(correction_path);
    };
    Err(discard(correction_path, error))
}

/// Removes the correction whose exercises failed with `error`, and gives the
/// error to report: `error` once no correction stays, else
/// [`StudyError::Partial`].
fn discard(correction: String, error: StudyError) -> StudyError {
    match std::fs::remove_file(&correction) {
        Err(removal) if removal.kind() != std::io::ErrorKind::NotFound => StudyError::Partial {
            correction,
            removal,
            source: Box::new(error),
        },
        Ok(()) | Err(_) => error,
    }
}

/// The correction's path: the exercises file's folder and stem, then
/// `suffix`, then the same extension.
fn correction_path(path: &str, suffix: &str) -> Result<String, StudyError> {
    let candidate = Path::new(path);
    let extension = candidate
        .extension()
        .and_then(std::ffi::OsStr::to_str)
        .ok_or_else(|| StudyError::Invalid(format!("{path:?} has no extension")))?;
    let stem = candidate
        .file_stem()
        .and_then(std::ffi::OsStr::to_str)
        .ok_or_else(|| StudyError::Invalid(format!("{path:?} has no file name")))?;
    let folder = candidate
        .parent()
        .ok_or_else(|| StudyError::Invalid(format!("{path:?} has no folder")))?;
    let correction = folder.join(format!("{stem}{suffix}.{}", extension.to_ascii_lowercase()));
    correction.into_string().map_err(|not_utf8| {
        StudyError::Invalid(format!("{} is not a UTF-8 path", not_utf8.display()))
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{
        CancellationToken, CodeExample, ExercisesArgs, MAX_EXERCISES_BYTES, Part, StudyError,
        correction_path, discard, write,
    };

    fn path_in(dir: &std::path::Path, name: &str) -> String {
        dir.join(name).to_string_lossy().into_owned()
    }

    fn args(path: &str, exercises: &serde_json::Value) -> ExercisesArgs {
        serde_json::from_value(json!({
            "path": path,
            "language": "fr",
            "format": "md",
            "open": false,
            "title": "Pointeurs",
            "exercises": exercises
        }))
        .expect("the arguments parse")
    }

    fn two_exercises() -> serde_json::Value {
        json!([
            {
                "level": "hard",
                "statement": "Écris une fonction qui échange deux entiers.",
                "answer": "On passe leurs adresses.",
                "answerCode": "void swap(int *a, int *b);",
                "codeLanguage": "c",
                "pages": "page 4"
            },
            {
                "level": "easy",
                "statement": "Que vaut `*p` ?",
                "code": "int x = 3;\nint *p = &x;",
                "codeLanguage": "c",
                "answer": "3."
            }
        ])
    }

    #[test]
    fn the_exercises_are_grouped_by_level_and_the_correction_follows_them() {
        let dir = tempfile::tempdir().expect("a folder");
        let path = path_in(dir.path(), "exercices.md");
        let (exercises, correction) = args(&path, &two_exercises())
            .documents()
            .expect("the exercises are valid");
        assert_eq!(exercises.kind, "Exercices");
        assert_eq!(
            exercises.parts[..3],
            [
                Part::Heading("Facile".to_owned()),
                Part::Subheading("Exercice 1".to_owned()),
                Part::Text("Que vaut `*p` ?".to_owned()),
            ]
        );
        assert!(
            exercises
                .parts
                .contains(&Part::Heading("Difficile".to_owned()))
        );
        assert!(
            exercises
                .parts
                .contains(&Part::Source("Source : page 4".to_owned()))
        );
        assert!(!exercises.parts.contains(&Part::Text("3.".to_owned())));
        assert_eq!(correction.kind, "Corrigé");
        assert_eq!(
            correction.parts,
            [
                Part::Subheading("Exercice 1".to_owned()),
                Part::Text("3.".to_owned()),
                Part::Subheading("Exercice 2".to_owned()),
                Part::Text("On passe leurs adresses.".to_owned()),
                Part::Code(CodeExample {
                    language: Some("c".to_owned()),
                    code: "void swap(int *a, int *b);".to_owned(),
                    caption: None,
                }),
            ]
        );
    }

    #[test]
    fn the_correction_is_written_beside_the_exercises() {
        let dir = tempfile::tempdir().expect("a folder");
        let path = path_in(dir.path(), "exercices.md");
        let correction = write(&args(&path, &two_exercises()), &CancellationToken::new())
            .expect("the pair is written");
        assert_eq!(correction, path_in(dir.path(), "exercices-corrige.md"));
        let written = std::fs::read_to_string(&path).expect("the exercises read");
        assert!(written.contains("## Facile"), "{written}");
        assert!(!written.contains("On passe leurs adresses."), "{written}");
        let answers = std::fs::read_to_string(&correction).expect("the correction reads");
        assert!(answers.contains("On passe leurs adresses."), "{answers}");
    }

    #[test]
    fn an_exercise_without_an_answer_writes_nothing() {
        let dir = tempfile::tempdir().expect("a folder");
        let path = path_in(dir.path(), "exercices.md");
        let exercises = json!([{ "level": "easy", "statement": "Une question", "answer": "  " }]);
        let error = write(&args(&path, &exercises), &CancellationToken::new())
            .expect_err("an exercise without an answer is refused");
        assert!(matches!(error, StudyError::Invalid(_)), "{error:?}");
        assert!(!std::path::Path::new(&path).exists());
        assert!(!dir.path().join("exercices-corrige.md").exists());
    }

    #[test]
    fn the_title_counts_in_both_documents_bounds() {
        // The title leaves 100 bytes: only the document given more is refused.
        let past = "x".repeat(101);
        for (statement, answer, refused) in [
            (past.as_str(), "y", "the exercises is longer"),
            ("y", past.as_str(), "the correction is longer"),
        ] {
            let exercises = json!([{ "level": "easy", "statement": statement, "answer": answer }]);
            let mut long = args("/c/exercices.md", &exercises);
            long.title = "x".repeat(MAX_EXERCISES_BYTES - 100);
            let error = long.documents().expect_err("the document is refused");
            assert!(error.to_string().contains(refused), "{error}");
        }
    }

    #[test]
    fn a_cancelled_call_writes_nothing() {
        let dir = tempfile::tempdir().expect("a folder");
        let path = path_in(dir.path(), "exercices.md");
        let cancel = CancellationToken::new();
        cancel.cancel();
        let error =
            write(&args(&path, &two_exercises()), &cancel).expect_err("the write is cancelled");
        assert!(matches!(error, StudyError::Cancelled), "{error:?}");
        assert!(!std::path::Path::new(&path).exists());
    }

    #[test]
    fn an_existing_correction_is_kept_and_nothing_is_written() {
        let dir = tempfile::tempdir().expect("a folder");
        let path = path_in(dir.path(), "exercices.md");
        let correction = dir.path().join("exercices-corrige.md");
        std::fs::write(&correction, "écrit à la main").expect("a correction");
        let error = write(&args(&path, &two_exercises()), &CancellationToken::new())
            .expect_err("the correction's path is taken");
        assert!(matches!(error, StudyError::FileExists { .. }), "{error:?}");
        assert_eq!(
            std::fs::read_to_string(&correction).expect("the correction reads"),
            "écrit à la main"
        );
        assert!(!std::path::Path::new(&path).exists());
    }

    #[test]
    fn existing_exercises_are_kept_and_no_correction_stays() {
        let dir = tempfile::tempdir().expect("a folder");
        let path = path_in(dir.path(), "exercices.md");
        std::fs::write(&path, "écrit à la main").expect("the exercises");
        let error = write(&args(&path, &two_exercises()), &CancellationToken::new())
            .expect_err("the path is taken");
        assert!(
            matches!(&error, StudyError::FileExists { path: taken } if *taken == path),
            "{error:?}"
        );
        assert_eq!(
            std::fs::read_to_string(&path).expect("the exercises read"),
            "écrit à la main"
        );
        assert!(!dir.path().join("exercices-corrige.md").exists());
    }

    #[test]
    fn a_correction_that_cannot_be_removed_is_reported() {
        let dir = tempfile::tempdir().expect("a folder");
        let failed = || StudyError::Invalid("not written".to_owned());
        let gone = path_in(dir.path(), "absent-corrige.md");
        let error = discard(gone, failed());
        assert!(matches!(error, StudyError::Invalid(_)), "{error:?}");
        // `remove_file` refuses a folder.
        let folder = path_in(dir.path(), "exercices-corrige.md");
        std::fs::create_dir(&folder).expect("a folder");
        let error = discard(folder, failed());
        assert!(matches!(error, StudyError::Partial { .. }), "{error:?}");
    }

    #[test]
    fn failed_exercises_leave_no_correction_behind() {
        let dir = tempfile::tempdir().expect("a folder");
        let path = path_in(dir.path(), "exercices.md");
        // A folder where the exercises must go: their write fails after the
        // correction's succeeded.
        std::fs::create_dir(&path).expect("a folder");
        let error = write(&args(&path, &two_exercises()), &CancellationToken::new())
            .expect_err("the exercises cannot be written");
        assert!(matches!(error, StudyError::FileExists { .. }), "{error:?}");
        assert!(!dir.path().join("exercices-corrige.md").exists());
        std::fs::remove_dir(&path).expect("the folder goes");
        write(&args(&path, &two_exercises()), &CancellationToken::new())
            .expect("the second try writes the pair");
    }

    #[test]
    fn the_correction_keeps_the_stem_the_folder_and_the_extension() {
        let dir = tempfile::tempdir().expect("a folder");
        assert_eq!(
            correction_path(&path_in(dir.path(), "Cours.PDF"), "-corrige")
                .expect("a correction path"),
            path_in(dir.path(), "Cours-corrige.pdf")
        );
        assert_eq!(
            correction_path(&path_in(dir.path(), "a.b.docx"), "-corrige")
                .expect("a correction path"),
            path_in(dir.path(), "a.b-corrige.docx")
        );
        let error = correction_path("/tmp/exercices", "-corrige").expect_err("the path is refused");
        assert!(matches!(error, StudyError::Invalid(_)), "{error:?}");
    }
}
