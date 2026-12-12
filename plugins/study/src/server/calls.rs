//! One call, from its arguments from the model to the work it does.

use parking_lot::Mutex;
use rmcp::handler::server::tool::parse_json_object;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, ErrorData,
};
use serde::Deserialize;
use tokio_util::sync::CancellationToken;

use crate::StudyError;
use crate::course::{self, Course};
use crate::exercises;
use crate::quiz::{Question, QuizStore};
use crate::sheet;

use super::answers::{cancelled, course_text, quiz_response, task_failed, tool_error};
use super::tools::StudyTool;

/// One parsed request, so the blocking work takes only typed values.
enum Job {
    /// Read a course file.
    Read(ReadArgs),
    /// Write the sheet the model composed.
    Write(WriteArgs),
    /// Write the exercises and their correction.
    WriteExercises(WriteExercisesArgs),
    /// Start an oral quiz.
    QuizStart(QuizStartArgs),
    /// Record the model's judgment of one answer.
    QuizAnswer(QuizAnswerArgs),
    /// Read a quiz's score.
    QuizScore(QuizScoreArgs),
}

/// The arguments of `study.read_course`, from the model.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReadArgs {
    path: String,
}

/// The arguments of `study.write_sheet`, from the model.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WriteArgs {
    path: String,
    title: String,
    content: String,
}

/// The arguments of `study.write_exercises`, from the model.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct WriteExercisesArgs {
    path: String,
    title: String,
    exercises: String,
    answers: String,
}

/// The arguments of `study.quiz_start`, from the model.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct QuizStartArgs {
    quiz_id: String,
    questions: Vec<Question>,
}

/// The arguments of `study.quiz_answer`, from the model.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct QuizAnswerArgs {
    quiz_id: String,
    correct: bool,
}

/// The arguments of `study.quiz_score`, from the model.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct QuizScoreArgs {
    quiz_id: String,
}

/// Runs one parsed request, off the async threads when it touches a file.
pub(super) async fn dispatch(
    request: CallToolRequestParams,
    quizzes: &Mutex<QuizStore>,
    cancel: CancellationToken,
) -> Result<CallToolResponse, ErrorData> {
    let Some(tool) = StudyTool::from_name(request.name.as_ref()) else {
        return Err(ErrorData::invalid_params(
            format!("unknown tool {}", request.name),
            None,
        ));
    };
    let job = match tool {
        StudyTool::ReadCourse => {
            Job::Read(parse_json_object(request.arguments.unwrap_or_default())?)
        }
        StudyTool::WriteSheet => {
            Job::Write(parse_json_object(request.arguments.unwrap_or_default())?)
        }
        StudyTool::WriteExercises => {
            Job::WriteExercises(parse_json_object(request.arguments.unwrap_or_default())?)
        }
        StudyTool::QuizStart => {
            Job::QuizStart(parse_json_object(request.arguments.unwrap_or_default())?)
        }
        StudyTool::QuizAnswer => {
            Job::QuizAnswer(parse_json_object(request.arguments.unwrap_or_default())?)
        }
        StudyTool::QuizScore => {
            Job::QuizScore(parse_json_object(request.arguments.unwrap_or_default())?)
        }
    };
    if cancel.is_cancelled() {
        return Err(cancelled());
    }
    match job {
        Job::Read(args) => read(args, cancel).await,
        Job::Write(args) => write(args, cancel).await,
        Job::WriteExercises(args) => write_exercises(args, cancel).await,
        Job::QuizStart(args) => Ok(quiz_response(
            quizzes.lock().start(&args.quiz_id, args.questions),
        )),
        Job::QuizAnswer(args) => Ok(quiz_response(
            quizzes.lock().answer(&args.quiz_id, args.correct),
        )),
        Job::QuizScore(args) => Ok(quiz_response(quizzes.lock().score(&args.quiz_id))),
    }
}

/// Reads a course on the blocking pool; a cancel stops the wait and the
/// extraction between two pages.
async fn read(args: ReadArgs, cancel: CancellationToken) -> Result<CallToolResponse, ErrorData> {
    let source = args.path.clone();
    let token = cancel.clone();
    let task = tokio::task::spawn_blocking(move || read_course(&args.path, &token));
    let result = tokio::select! {
        () = cancel.cancelled() => return Err(cancelled()),
        result = task => result.map_err(task_failed)?,
    };
    match result {
        Ok(course) => Ok(CallToolResult::success(vec![ContentBlock::text(course_text(
            &source, &course,
        ))])
        .into()),
        Err(StudyError::Cancelled) => Err(cancelled()),
        Err(error) => Ok(tool_error(&error)),
    }
}

/// Writes the sheet on the blocking pool. The task checks the token before
/// the write, then the file is written whole: a cancel that arrives while the
/// write runs cannot undo it, so the call answers with what happened.
async fn write(args: WriteArgs, cancel: CancellationToken) -> Result<CallToolResponse, ErrorData> {
    let path = args.path.clone();
    let title = args.title.clone();
    let task = tokio::task::spawn_blocking(move || {
        sheet::write(&args.path, &args.title, &args.content, &cancel)
    });
    match task.await.map_err(task_failed)? {
        Ok(()) => Ok(CallToolResult::success(vec![ContentBlock::text(format!(
            "Wrote the revision sheet {title:?} to {path}."
        ))])
        .into()),
        Err(StudyError::Cancelled) => Err(cancelled()),
        Err(error) => Ok(tool_error(&error)),
    }
}

/// Writes the exercises and their correction on the blocking pool. Both
/// contents are checked before the first file; a cancel before it writes
/// nothing, and a failure on the second file is reported as a partial pair.
async fn write_exercises(
    args: WriteExercisesArgs,
    cancel: CancellationToken,
) -> Result<CallToolResponse, ErrorData> {
    let path = args.path.clone();
    let title = args.title.clone();
    let task = tokio::task::spawn_blocking(move || {
        exercises::write(
            &args.path,
            &args.title,
            &args.exercises,
            &args.answers,
            &cancel,
        )
    });
    match task.await.map_err(task_failed)? {
        Ok(correction) => Ok(CallToolResult::success(vec![ContentBlock::text(format!(
            "Wrote the exercises {title:?} to {path} and their correction to {correction}."
        ))])
        .into()),
        Err(StudyError::Cancelled) => Err(cancelled()),
        Err(error) => Ok(tool_error(&error)),
    }
}

/// Reads a course, checking the token before and after the extraction.
fn read_course(path: &str, cancel: &CancellationToken) -> Result<Course, StudyError> {
    if cancel.is_cancelled() {
        return Err(StudyError::Cancelled);
    }
    let course = course::read(path, cancel)?;
    if cancel.is_cancelled() {
        return Err(StudyError::Cancelled);
    }
    Ok(course)
}
