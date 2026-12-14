//! `jarvis.study` (EF-23, EF-24, spec §6.4.5): reads a course
//! file page by page, writes the revision sheet and the exercises the model
//! composed, and runs an oral quiz with a score.
//!
//! `study.read_course` returns the text of a PDF, Word or `PowerPoint` file with
//! its source pages or slides. `study.write_sheet` and `study.write_exercises`
//! take the structure the model filled (sections, key points, definitions,
//! code examples, pitfalls, summary; exercises by level with their answers)
//! and lay it out with the plugin's own template: an HTML page, the same
//! design printed to A4 PDF pages with `lopdf`, a Word document through
//! `jarvis-ooxml`, or Markdown; PDF unless the model asks for another format.
//! The exercises' correction is a second file, beside the exercises, and a
//! written document opens with the system's program. The quiz tools keep the
//! questions, the current one and the score in memory, under a quiz id, and
//! tell the model to answer in one short sentence.
//!
//! The revision cards are the plugin's own record: decks of cards, a question
//! and its answer each, reviewed on the Leitner system (`study.decks`,
//! `study.cards_due`, `study.add_card`, `study.review_card`), kept in
//! `cards.json` under `<data folder>/plugin-data/jarvis.study/`. The plugin's
//! window lists the decks and the cards due today, reviews them, and adds a
//! card.
//!
//! Every path comes from the permission gate, which declares and checks it in
//! the manifest; the server validates it again.
//!
//! ```
//! assert_eq!(jarvis_study::MAX_TEXT_BYTES, 256 * 1024);
//! assert_eq!(jarvis_study::MAX_QUESTIONS, 10);
//! assert_eq!(jarvis_study::INTERVAL_DAYS, [1, 2, 4, 7, 14]);
//! ```

#![forbid(unsafe_code)]
mod cards;
mod course;
mod document;
mod error;
mod exercises;
mod opening;
mod output;
mod quiz;
mod render;
mod server;
mod sheet;

pub use cards::{
    DECK_MAX_CHARS, INTERVAL_DAYS, MAX_CARDS, MAX_DECKS, MAX_DUE_LISTED, SIDE_MAX_CHARS,
};
pub use course::{Course, Kind, MAX_TEXT_BYTES, Page};
pub use error::StudyError;
pub use exercises::{CORRECTION_SUFFIX, MAX_EXERCISES, MAX_EXERCISES_BYTES};
pub use quiz::{MAX_QUESTIONS, MAX_QUIZZES};
pub use server::{
    QUIZ_ANSWER, QUIZ_SCORE, QUIZ_START, READ_COURSE, StudyServer, WRITE_EXERCISES, WRITE_SHEET,
};
pub use sheet::{MAX_LIST_ITEMS, MAX_SECTIONS, MAX_SHEET_BYTES, MAX_TITLE_CHARS};
