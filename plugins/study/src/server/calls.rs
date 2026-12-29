//! One call, from its arguments from the model to the work it does.

use jarvis_protocol::Lang;
use parking_lot::Mutex;
use rmcp::handler::server::tool::parse_json_object;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, ErrorData,
};
use serde::Deserialize;
use tokio_util::sync::CancellationToken;

use crate::StudyError;
use crate::course::{self, Course};
use crate::document::DEFAULT_LANGUAGE;
use crate::exercises::{self, ExercisesArgs};
use crate::opening;
use crate::output;
use crate::quiz::{Question, QuizStore};
use crate::sheet::SheetArgs;

use super::answers::{
    Written, cancelled, course_text, quiz_response, task_failed, text_response, tool_error, written,
};
use super::record::{AddCardArgs, DecksArgs, DueArgs, Record, ReviewArgs};
use super::tools::{QUIZ_ANSWER, StudyTool};

/// One parsed request, so the blocking work takes only typed values.
enum Job {
    /// Read a course file.
    Read(ReadArgs),
    /// Write the sheet the model filled.
    Write(SheetArgs),
    /// Write the exercises and their correction.
    WriteExercises(ExercisesArgs),
    /// Start an oral quiz.
    QuizStart(QuizStartArgs),
    /// Record the model's judgment of one answer.
    QuizAnswer(QuizAnswerArgs),
    /// Read a quiz's score.
    QuizScore(QuizScoreArgs),
    /// List the decks of revision cards.
    Decks(DecksArgs),
    /// List the cards due today.
    CardsDue(DueArgs),
    /// Add a revision card.
    AddCard(AddCardArgs),
    /// Count one review of a card.
    ReviewCard(ReviewArgs),
}

/// The arguments of `study.read_course`, from the model.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReadArgs {
    path: String,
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
    cards: &Record,
    cancel: CancellationToken,
    turn_language: Option<Lang>,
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
            let mut args: SheetArgs = parse_json_object(request.arguments.unwrap_or_default())?;
            args.language = args.language.or(turn_language);
            Job::Write(args)
        }
        StudyTool::WriteExercises => {
            let mut args: ExercisesArgs = parse_json_object(request.arguments.unwrap_or_default())?;
            args.language = args.language.or(turn_language);
            Job::WriteExercises(args)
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
        StudyTool::Decks => Job::Decks(parse_json_object(request.arguments.unwrap_or_default())?),
        StudyTool::CardsDue => {
            Job::CardsDue(parse_json_object(request.arguments.unwrap_or_default())?)
        }
        StudyTool::AddCard => {
            Job::AddCard(parse_json_object(request.arguments.unwrap_or_default())?)
        }
        StudyTool::ReviewCard => {
            Job::ReviewCard(parse_json_object(request.arguments.unwrap_or_default())?)
        }
    };
    if cancel.is_cancelled() {
        return Err(cancelled());
    }
    match job {
        Job::Read(args) => read(args, cancel).await,
        Job::Write(args) => write(args, cancel).await,
        Job::WriteExercises(args) => write_exercises(args, cancel).await,
        Job::QuizStart(args) => Ok(quiz_call(quizzes, &args.quiz_id, |quizzes| {
            quizzes.start(&args.quiz_id, args.questions)
        })),
        Job::QuizAnswer(args) => Ok(quiz_call(quizzes, &args.quiz_id, |quizzes| {
            let lang = turn_language.unwrap_or(DEFAULT_LANGUAGE);
            quizzes.answer(&args.quiz_id, args.correct, lang)
        })),
        Job::QuizScore(args) => Ok(quiz_call(quizzes, &args.quiz_id, |quizzes| {
            quizzes.score(&args.quiz_id)
        })),
        Job::Decks(args) => Ok(text_response(cards.decks(args).await)),
        Job::CardsDue(args) => Ok(text_response(cards.due(args).await)),
        Job::AddCard(args) => Ok(text_response(cards.add(args).await)),
        Job::ReviewCard(args) => Ok(text_response(cards.review(args).await)),
    }
}

/// What `call` on the quiz `id` gives, with the answer it then waits for,
/// read under the same lock.
fn quiz_call(
    quizzes: &Mutex<QuizStore>,
    id: &str,
    call: impl FnOnce(&mut QuizStore) -> Result<String, StudyError>,
) -> CallToolResponse {
    let mut quizzes = quizzes.lock();
    let result = call(&mut quizzes);
    let awaits = quizzes.awaits(id, QUIZ_ANSWER);
    quiz_response(result, awaits)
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

/// Writes the sheet on the blocking pool, then opens it. The task checks
/// the token before the write, then the file is written whole: a cancel that
/// arrives while the write runs cannot undo it, so the call answers with what
/// happened.
async fn write(args: SheetArgs, cancel: CancellationToken) -> Result<CallToolResponse, ErrorData> {
    let task = tokio::task::spawn_blocking(move || -> Result<Written, StudyError> {
        let document = args.document()?;
        if cancel.is_cancelled() {
            return Err(StudyError::Cancelled);
        }
        output::write(&args.path, args.format, &document)?;
        Ok(Written {
            what: "the revision sheet",
            title: document.title,
            format: args.format,
            opened: args.open.then(|| opening::open(&args.path)),
            path: args.path,
            correction: None,
        })
    });
    respond(task.await.map_err(task_failed)?)
}

/// Writes the exercises and their correction on the blocking pool, then
/// opens the exercises. Both documents are checked before the first file; a
/// cancel before it writes nothing, and an existing correction refuses the
/// call.
async fn write_exercises(
    args: ExercisesArgs,
    cancel: CancellationToken,
) -> Result<CallToolResponse, ErrorData> {
    let task = tokio::task::spawn_blocking(move || -> Result<Written, StudyError> {
        let correction = exercises::write(&args, &cancel)?;
        Ok(Written {
            what: "the exercises",
            title: args.title.trim().to_owned(),
            format: args.format,
            opened: args.open.then(|| opening::open(&args.path)),
            path: args.path,
            correction: Some(correction),
        })
    });
    respond(task.await.map_err(task_failed)?)
}

/// What a writer's outcome gives the model.
fn respond(result: Result<Written, StudyError>) -> Result<CallToolResponse, ErrorData> {
    match result {
        Ok(done) => Ok(CallToolResult::success(vec![ContentBlock::text(written(&done))]).into()),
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
