//! The reminders server as the core starts it: a real child process over
//! stdio, its tools, its file, and the notices it sends on its own.

use std::time::Duration;

use jarvis_plugins::StdioLauncher;
use jarvis_protocol::{
    Lang, McpLauncher, McpServerSpec, McpSession, PluginId, PluginNoticeMessage, SaidResult,
    SaidTurn, ToolCall, ToolCallId, ToolContent, ToolOutcome, TurnId,
};
use serde_json::{Value, json};
use tokio::sync::mpsc;
use tokio::time::timeout;
use tokio_util::sync::CancellationToken;

/// Long enough for a loaded runner, far below the test's 30 s limit.
const WAIT: Duration = Duration::from_secs(10);

/// The plugin's id.
const PLUGIN: &str = "jarvis.reminders";

fn call(tool: &str, arguments: Value) -> ToolCall {
    ToolCall {
        id: ToolCallId::new(format!("call-{tool}")),
        plugin_id: PluginId::new(PLUGIN),
        tool: tool.to_owned(),
        arguments,
        decision: None,
        summary: None,
        label: None,
    }
}

#[tokio::test]
#[expect(
    clippy::too_many_lines,
    reason = "one journey through every tool reads better in one piece"
)]
async fn a_reminder_is_created_listed_answered_and_saved_locally() {
    let data = tempfile::tempdir().expect("a data folder");
    let (sender, mut notices) = mpsc::channel(8);
    let server = McpServerSpec {
        name: "reminders".to_owned(),
        prepare_cards: false,
        home_read: None,
        command: env!("CARGO_BIN_EXE_jarvis-reminders").to_owned(),
        args: Vec::new(),
        env: vec![(
            "JARVIS_DATA_DIR".to_owned(),
            data.path().to_string_lossy().into_owned(),
        )],
        accounts: None,
    };
    let session = timeout(
        WAIT,
        StdioLauncher.start(&PluginId::new(PLUGIN), &server, sender),
    )
    .await
    .expect("the start took too long")
    .expect("the reminders server starts");
    let turn = TurnId::new("t-38");
    let call_tool = |tool: &str, arguments: Value| {
        let request = call(tool, arguments);
        let session = &session;
        let turn = &turn;
        async move {
            let result = timeout(
                WAIT,
                session.call(turn, Lang::Fr, &request, CancellationToken::new()),
            )
            .await
            .expect("the call took too long");
            let Some(ToolContent::Text { text }) = result.content.first() else {
                panic!("no text in {result:?}");
            };
            text.clone()
        }
    };

    // The present minute is due at once: it rings as a spoken notice.
    let zone = jiff::tz::TimeZone::get("Europe/Paris").expect("a zone");
    let now = jiff::Timestamp::now().to_zoned_datetime(zone);
    let created = call_tool(
        "reminders.create",
        json!({
            "text": "appeler Paul",
            "at": now.strftime("%Y-%m-%dT%H:%M").to_string(),
            "timeZone": "Europe/Paris"
        }),
    )
    .await;
    assert!(created.contains("appeler Paul"), "{created}");
    let (_, shown) = timeout(WAIT, rung(&mut notices))
        .await
        .expect("a notice arrived")
        .expect("a notice");
    let PluginNoticeMessage::Show(notice) = shown else {
        panic!("no notice: {shown:?}");
    };
    assert_eq!(notice.text.get(Lang::Fr), "Rappel : appeler Paul.");
    assert_eq!(notice.text.get(Lang::En), "Reminder: appeler Paul.");
    assert!(notice.spoken);
    assert!(
        notice
            .tag
            .as_deref()
            .is_some_and(|tag| tag.starts_with("reminder-")),
        "{:?}",
        notice.tag
    );
    assert_eq!(notice.actions.len(), 2);

    let listed = call_tool("reminders.list", json!({})).await;
    assert!(listed.contains("appeler Paul"), "{listed}");
    let id = id_of(&listed);

    // The file holds it, in the plugin's own folder.
    let file = data
        .path()
        .join("plugin-data")
        .join(PLUGIN)
        .join("reminders.json");
    let stored = std::fs::read_to_string(&file).expect("the reminders file");
    assert!(stored.contains("appeler Paul"), "{stored}");

    // « C'est fait » closes the notice and the reminder.
    let done = call_tool("reminders.done", json!({ "id": id })).await;
    assert!(done.contains("done"), "{done}");
    let (_, closed) = timeout(WAIT, rung(&mut notices))
        .await
        .expect("a clear arrived")
        .expect("a clear");
    assert!(
        matches!(&closed, PluginNoticeMessage::Clear(clear) if clear.tag == format!("reminder-{id}")),
        "{closed:?}"
    );
    let listed = call_tool("reminders.list", json!({})).await;
    assert_eq!(listed, "No reminder.");

    // A second one is postponed, then cancelled.
    let second = call_tool(
        "reminders.create",
        json!({
            "text": "sortir le linge",
            "at": "2020-01-01T10:00:00",
            "timeZone": "Europe/Paris",
            "repeat": "daily"
        }),
    )
    .await;
    assert!(second.contains("sortir le linge"), "{second}");
    let (_, shown) = timeout(WAIT, rung(&mut notices))
        .await
        .expect("a notice arrived")
        .expect("a notice");
    let PluginNoticeMessage::Show(notice) = shown else {
        panic!("no notice: {shown:?}");
    };
    assert_eq!(notice.text.get(Lang::Fr), "Rappel : sortir le linge.");
    let listed = call_tool("reminders.list", json!({})).await;
    let id = id_of(&listed);
    let snoozed = call_tool("reminders.snooze", json!({ "id": id, "minutes": 10 })).await;
    assert!(snoozed.contains("will ring again"), "{snoozed}");
    let (_, closed) = timeout(WAIT, rung(&mut notices))
        .await
        .expect("a clear arrived")
        .expect("a clear");
    assert!(
        matches!(closed, PluginNoticeMessage::Clear(_)),
        "{closed:?}"
    );
    let cancelled = call_tool("reminders.cancel", json!({ "id": id })).await;
    assert!(cancelled.contains("cancelled"), "{cancelled}");
    let listed = call_tool("reminders.list", json!({})).await;
    assert_eq!(listed, "No reminder.");
    session.stop().await;
}

#[tokio::test]
async fn a_reminder_missed_before_the_start_rings_at_once() {
    let data = tempfile::tempdir().expect("a data folder");
    let folder = data.path().join("plugin-data").join(PLUGIN);
    std::fs::create_dir_all(&folder).expect("the plugin's folder");
    std::fs::write(
        folder.join("reminders.json"),
        json!({
            "version": 1,
            "reminders": [{
                "id": "rem-1",
                "text": "appeler Paul",
                "at": "2020-01-01T09:00:00",
                "timeZone": "Europe/Paris",
                "repeat": "once",
                "days": [],
                "createdAtMs": 0
            }]
        })
        .to_string(),
    )
    .expect("the reminders file");
    let (sender, mut notices) = mpsc::channel(8);
    let server = McpServerSpec {
        name: "reminders".to_owned(),
        prepare_cards: false,
        home_read: None,
        command: env!("CARGO_BIN_EXE_jarvis-reminders").to_owned(),
        args: Vec::new(),
        env: vec![(
            "JARVIS_DATA_DIR".to_owned(),
            data.path().to_string_lossy().into_owned(),
        )],
        accounts: None,
    };
    let session = timeout(
        WAIT,
        StdioLauncher.start(&PluginId::new(PLUGIN), &server, sender),
    )
    .await
    .expect("the start took too long")
    .expect("the reminders server starts");
    let (_, shown) = timeout(WAIT, rung(&mut notices))
        .await
        .expect("a notice arrived")
        .expect("a notice");
    let PluginNoticeMessage::Show(notice) = shown else {
        panic!("no notice: {shown:?}");
    };
    assert_eq!(notice.text.get(Lang::Fr), "Rappel : appeler Paul.");
    assert_eq!(notice.text.get(Lang::En), "Reminder: appeler Paul.");
    assert_eq!(notice.tag.as_deref(), Some("reminder-rem-1"));
    session.stop().await;
}

/// What the server answers to a call of the turn `turn`, with what the user
/// said.
async fn answered(
    session: &dyn McpSession,
    turn: &str,
    said: &[SaidTurn],
    tool: &str,
    arguments: Value,
) -> ((ToolOutcome, bool), String) {
    let request = call(tool, arguments);
    let turn = TurnId::new(turn);
    let call = session.call_with_said(&turn, Lang::Fr, said, &request, CancellationToken::new());
    let Ok(SaidResult { result, unrun }) = timeout(WAIT, call).await else {
        panic!("the call took too long");
    };
    let Some(ToolContent::Text { text }) = result.content.first() else {
        panic!("no text in {result:?}");
    };
    ((result.outcome, unrun), text.clone())
}

/// The words come with the call: they are checked, they give the time added,
/// and the same time is added once a turn (ADR-0182).
#[tokio::test]
async fn the_users_words_check_and_add_the_time_once_a_turn() {
    let data = tempfile::tempdir().expect("a data folder");
    let (sender, _notices) = mpsc::channel(8);
    let server = McpServerSpec {
        name: "reminders".to_owned(),
        prepare_cards: false,
        home_read: None,
        command: env!("CARGO_BIN_EXE_jarvis-reminders").to_owned(),
        args: Vec::new(),
        env: vec![(
            "JARVIS_DATA_DIR".to_owned(),
            data.path().to_string_lossy().into_owned(),
        )],
        accounts: None,
    };
    let session = timeout(
        WAIT,
        StdioLauncher.start(&PluginId::new(PLUGIN), &server, sender),
    )
    .await
    .expect("the start took too long")
    .expect("the reminders server starts");
    let said = |words: &str| {
        [SaidTurn {
            said: words.to_owned(),
            ..SaidTurn::default()
        }]
    };
    let timer = json!({
        "daySaid": "",
        "timeSaid": "dix minutes",
        "text": "Minuteur",
        "at": "2099-01-01T10:00"
    });

    let (outcome, told) = answered(&*session, "t1", &[], "reminders.create", timer.clone()).await;
    assert_eq!(outcome, (ToolOutcome::Failed, true), "{told}");
    let unsaid = said("mets un minuteur de dix");
    let (outcome, told) =
        answered(&*session, "t1", &unsaid, "reminders.create", timer.clone()).await;
    assert_eq!(outcome, (ToolOutcome::Failed, true), "{told}");
    let asked = said("mets un minuteur de dix minutes");
    let (outcome, told) = answered(&*session, "t1", &asked, "reminders.create", timer).await;
    assert_eq!(outcome, (ToolOutcome::Done, false), "{told}");

    let (_, listed) = answered(&*session, "t2", &[], "reminders.list", json!({})).await;
    let id = id_of(&listed);
    let more = said("rajoute 5 minutes");
    // The end the model works out is left aside.
    let change = json!({ "id": id, "daySaid": "", "timeSaid": "", "at": "2099-01-01T10:00" });
    let update = "reminders.update";
    let (outcome, told) = answered(&*session, "t2", &more, update, change.clone()).await;
    assert_eq!(outcome, (ToolOutcome::Done, false), "{told}");
    let (_, once) = answered(&*session, "t2", &[], "reminders.list", json!({})).await;
    let (outcome, told) = answered(&*session, "t2", &more, update, change.clone()).await;
    assert_eq!(outcome, (ToolOutcome::Failed, false), "{told}");
    assert!(told.contains("already made"), "{told}");
    let (_, twice) = answered(&*session, "t2", &[], "reminders.list", json!({})).await;
    assert_eq!(once, twice);
    // Asked again in another turn, it counts again.
    let (outcome, told) = answered(&*session, "t3", &more, update, change).await;
    assert_eq!(outcome, (ToolOutcome::Done, false), "{told}");
    session.stop().await;
}

/// The next notice or clear, past what comes next, sent at each turn of the
/// scheduler.
async fn rung(
    notices: &mut mpsc::Receiver<(PluginId, PluginNoticeMessage)>,
) -> Option<(PluginId, PluginNoticeMessage)> {
    loop {
        let message = notices.recv().await?;
        if !matches!(message.1, PluginNoticeMessage::Home(_)) {
            return Some(message);
        }
    }
}

/// The id of the only reminder a list holds, from its line
/// `- <id>: « … » …`.
fn id_of(listed: &str) -> String {
    let Some((id, _rest)) = listed
        .lines()
        .next()
        .and_then(|line| line.strip_prefix("- "))
        .and_then(|line| line.split_once(':'))
    else {
        panic!("no reminder line in {listed:?}");
    };
    id.to_owned()
}
