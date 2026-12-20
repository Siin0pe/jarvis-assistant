//! The plugin's tool names, each written once: a leaf the tool list and
//! each tool's schema import.

use jarvis_protocol_derive::WireName;
use serde::Deserialize;

/// The tools of this plugin, in the order the model sees them: each name
/// written once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, WireName)]
#[wire_name(get = "name", from = "from_name", all = "ALL")]
pub(crate) enum StudyTool {
    #[serde(rename = "study.read_course")]
    ReadCourse,
    #[serde(rename = "study.write_sheet")]
    WriteSheet,
    #[serde(rename = "study.write_exercises")]
    WriteExercises,
    #[serde(rename = "study.quiz_start")]
    QuizStart,
    #[serde(rename = "study.quiz_answer")]
    QuizAnswer,
    #[serde(rename = "study.quiz_score")]
    QuizScore,
    #[serde(rename = "study.decks")]
    Decks,
    #[serde(rename = "study.cards_due")]
    CardsDue,
    #[serde(rename = "study.add_card")]
    AddCard,
    #[serde(rename = "study.review_card")]
    ReviewCard,
}

/// The course reader's name.
pub const READ_COURSE: &str = StudyTool::ReadCourse.name();
/// The sheet writer's name.
pub const WRITE_SHEET: &str = StudyTool::WriteSheet.name();
/// The exercises writer's name.
pub const WRITE_EXERCISES: &str = StudyTool::WriteExercises.name();
/// The quiz starter's name.
pub const QUIZ_START: &str = StudyTool::QuizStart.name();
/// The quiz answer recorder's name.
pub const QUIZ_ANSWER: &str = StudyTool::QuizAnswer.name();
/// The quiz score reader's name.
pub const QUIZ_SCORE: &str = StudyTool::QuizScore.name();
