//! `jarvis.study` (JAR-33, JAR-34, EF-23, EF-24, spec §6.4.5): reads a course
//! file page by page, writes the revision sheet and the exercises the model
//! composed, and runs an oral quiz with a score.
//!
//! `study.read_course` returns the text of a PDF, Word or `PowerPoint` file with
//! its source pages or slides; `study.write_sheet` and `study.write_exercises`
//! write the model's documents through the OOXML code of `jarvis-ooxml`, the
//! crate the office plugin edits closed `.docx` files with. The exercises'
//! correction is a second file, beside the exercises. The quiz tools keep the
//! questions, the current one and the score in memory, under a quiz id.
//!
//! Every path comes from the permission gate, which declares and checks it in
//! the manifest; the server validates it again.
//!
//! ```
//! assert_eq!(jarvis_study::MAX_TEXT_BYTES, 256 * 1024);
//! assert_eq!(jarvis_study::MAX_QUESTIONS, 10);
//! ```

#![forbid(unsafe_code)]
mod course;
mod error;
mod exercises;
mod quiz;
mod server;
mod sheet;

pub use course::{Course, Kind, MAX_TEXT_BYTES, Page};
pub use error::StudyError;
pub use exercises::{CORRECTION_SUFFIX, MAX_EXERCISES_BYTES};
pub use quiz::{MAX_QUESTIONS, MAX_QUIZZES};
pub use server::{
    QUIZ_ANSWER, QUIZ_SCORE, QUIZ_START, READ_COURSE, StudyServer, WRITE_EXERCISES, WRITE_SHEET,
};
pub use sheet::{MAX_SHEET_BYTES, MAX_TITLE_CHARS};
