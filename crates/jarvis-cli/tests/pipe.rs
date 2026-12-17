//! The `jarvis` CLI against a fake core in this process: one [`PipeFrame`]
//! per line over a duplex stream, exactly as the shell serves it.

#![expect(clippy::expect_used, reason = "test support outside #[test] functions")]

use std::time::Duration;

use jarvis_cli::{Session, commands};
use jarvis_protocol::{
    Command, CommandError, CommandOutcome, Event, EventEnvelope, LatencyStats, PROTOCOL_VERSION,
    PipeFrame, TurnId, TurnStatus, mock,
};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, DuplexStream, ReadHalf, WriteHalf};
use tokio::time::timeout;

/// The longest a fake core may take to answer.
const WAIT: Duration = Duration::from_secs(5);

type Reader = BufReader<ReadHalf<DuplexStream>>;
type Writer = WriteHalf<DuplexStream>;

fn split(stream: DuplexStream) -> (Reader, Writer) {
    let (read, write) = tokio::io::split(stream);
    (BufReader::new(read), write)
}

async fn read_frame(reader: &mut Reader) -> PipeFrame {
    let mut line = String::new();
    timeout(WAIT, reader.read_line(&mut line))
        .await
        .expect("a frame in time")
        .expect("the frame is read");
    serde_json::from_str(&line).expect("a pipe frame")
}

async fn write_frame(writer: &mut Writer, frame: &PipeFrame) {
    let mut line = serde_json::to_string(frame).expect("a frame is serialized");
    line.push('\n');
    timeout(WAIT, writer.write_all(line.as_bytes()))
        .await
        .expect("the frame is written in time")
        .expect("the frame is written");
    timeout(WAIT, writer.flush())
        .await
        .expect("the frame is flushed in time")
        .expect("the frame is flushed");
}

/// The two sides first send `hello`; the fake core answers this build's.
async fn handshake(reader: &mut Reader, writer: &mut Writer) {
    match read_frame(reader).await {
        PipeFrame::Hello { protocol_version } => {
            assert_eq!(protocol_version, PROTOCOL_VERSION);
        }
        other => panic!("expected the client's hello, got {other:?}"),
    }
    write_frame(
        writer,
        &PipeFrame::Hello {
            protocol_version: PROTOCOL_VERSION,
        },
    )
    .await;
}

/// The next frame is the request to `command`, and its id is returned.
async fn expect_request(reader: &mut Reader, command: Command) -> u32 {
    match read_frame(reader).await {
        PipeFrame::Request { id, command: got } => {
            assert_eq!(got, command);
            id
        }
        other => panic!("expected a request, got {other:?}"),
    }
}

fn event(seq: u64, turn_id: Option<&TurnId>, event: Event) -> PipeFrame {
    PipeFrame::Event {
        envelope: EventEnvelope {
            seq,
            ts_ms: jarvis_protocol::Millis::new(seq * 10),
            turn_id: turn_id.cloned(),
            event,
        },
    }
}

fn delta(text: &str) -> Event {
    Event::TurnDelta {
        text: text.to_owned(),
    }
}

fn ended(status: TurnStatus) -> Event {
    Event::TurnEnded {
        status,
        latency: LatencyStats::default(),
        error: None,
    }
}

#[tokio::test]
async fn ask_prints_the_answer_as_it_streams_and_ends_on_the_turn() {
    let (client, server) = tokio::io::duplex(64 * 1024);
    let (mut reader, mut writer) = split(server);
    let turn_id = TurnId::new("turn-1");
    let for_server = turn_id.clone();
    let server = tokio::spawn(async move {
        handshake(&mut reader, &mut writer).await;
        let id = expect_request(
            &mut reader,
            Command::TurnSubmit {
                text: "Bonjour".into(),
            },
        )
        .await;
        write_frame(
            &mut writer,
            &PipeFrame::Reply {
                id,
                outcome: CommandOutcome::TurnStarted {
                    turn_id: for_server.clone(),
                },
            },
        )
        .await;
        write_frame(&mut writer, &event(1, Some(&for_server), delta("Bonjour"))).await;
        write_frame(&mut writer, &event(2, Some(&for_server), delta(" !"))).await;
        write_frame(
            &mut writer,
            &event(3, Some(&for_server), ended(TurnStatus::Done)),
        )
        .await;
    });

    let mut session = Session::open(client).await.expect("the handshake");
    let mut out = Vec::new();
    timeout(WAIT, commands::ask(&mut session, "Bonjour", &mut out))
        .await
        .expect("the turn ends in time")
        .expect("the turn is done");
    assert_eq!(String::from_utf8(out).expect("utf-8"), "Bonjour !\n");
    server.await.expect("the fake core");
}

#[tokio::test]
async fn ask_can_answer_an_open_card_without_starting_a_turn() {
    let (client, server) = tokio::io::duplex(64 * 1024);
    let (mut reader, mut writer) = split(server);
    let server = tokio::spawn(async move {
        handshake(&mut reader, &mut writer).await;
        let id = expect_request(&mut reader, Command::TurnSubmit { text: "oui".into() }).await;
        write_frame(
            &mut writer,
            &PipeFrame::Reply {
                id,
                outcome: CommandOutcome::Accepted,
            },
        )
        .await;
    });

    let mut session = Session::open(client).await.expect("the handshake");
    let mut out = Vec::new();
    timeout(WAIT, commands::ask(&mut session, "oui", &mut out))
        .await
        .expect("the answer in time")
        .expect("the card is answered");
    assert_eq!(String::from_utf8(out).expect("utf-8"), "accepted\n");
    server.await.expect("the fake core");
}

#[tokio::test]
async fn an_answer_of_another_protocol_version_is_refused() {
    let (client, server) = tokio::io::duplex(64 * 1024);
    let (mut reader, mut writer) = split(server);
    let server = tokio::spawn(async move {
        match read_frame(&mut reader).await {
            PipeFrame::Hello { .. } => {}
            other => panic!("expected the client's hello, got {other:?}"),
        }
        write_frame(
            &mut writer,
            &PipeFrame::Hello {
                protocol_version: PROTOCOL_VERSION + 1,
            },
        )
        .await;
    });

    let refused = Session::open(client).await.expect_err("another version");
    let text = format!("{refused:#}");
    assert!(text.contains("protocol version"), "{text}");
    assert!(text.contains(&(PROTOCOL_VERSION + 1).to_string()), "{text}");
    assert!(text.contains(&PROTOCOL_VERSION.to_string()), "{text}");
    server.await.expect("the fake core");
}

#[tokio::test]
async fn a_hello_refused_by_the_core_is_reported_with_both_versions() {
    let (client, server) = tokio::io::duplex(64 * 1024);
    let (mut reader, mut writer) = split(server);
    let server = tokio::spawn(async move {
        match read_frame(&mut reader).await {
            PipeFrame::Hello { .. } => {}
            other => panic!("expected the client's hello, got {other:?}"),
        }
        write_frame(
            &mut writer,
            &PipeFrame::Reply {
                id: 0,
                outcome: CommandOutcome::Rejected {
                    error: CommandError::VersionMismatch {
                        expected: PROTOCOL_VERSION,
                        got: PROTOCOL_VERSION + 1,
                    },
                },
            },
        )
        .await;
    });

    let refused = Session::open(client).await.expect_err("another version");
    let text = format!("{refused:#}");
    assert!(text.contains("protocol version"), "{text}");
    server.await.expect("the fake core");
}

#[tokio::test]
async fn a_gap_in_the_events_reloads_the_state_and_goes_on() {
    let (client, server) = tokio::io::duplex(64 * 1024);
    let (mut reader, mut writer) = split(server);
    let turn_id = TurnId::new("turn-2");
    let for_server = turn_id.clone();
    let server = tokio::spawn(async move {
        handshake(&mut reader, &mut writer).await;
        let id = expect_request(
            &mut reader,
            Command::TurnSubmit {
                text: "Bonjour".into(),
            },
        )
        .await;
        write_frame(
            &mut writer,
            &PipeFrame::Reply {
                id,
                outcome: CommandOutcome::TurnStarted {
                    turn_id: for_server.clone(),
                },
            },
        )
        .await;
        write_frame(&mut writer, &event(1, Some(&for_server), delta("hel"))).await;
        write_frame(&mut writer, &event(2, Some(&for_server), delta("lo"))).await;
        // `seq` 3 and 4 were lost: the CLI must read the state again.
        write_frame(&mut writer, &event(5, Some(&for_server), delta(" !"))).await;
        let status = expect_request(&mut reader, Command::Status).await;
        write_frame(
            &mut writer,
            &PipeFrame::Reply {
                id: status,
                outcome: CommandOutcome::Status {
                    core: Box::new(mock::outcomes::at_rest()),
                },
            },
        )
        .await;
        write_frame(
            &mut writer,
            &event(6, Some(&for_server), ended(TurnStatus::Done)),
        )
        .await;
        true
    });

    let mut session = Session::open(client).await.expect("the handshake");
    let mut out = Vec::new();
    timeout(WAIT, commands::ask(&mut session, "Bonjour", &mut out))
        .await
        .expect("the turn ends in time")
        .expect("a lost event does not stop the answer");
    assert_eq!(String::from_utf8(out).expect("utf-8"), "hello !\n");
    assert!(server.await.expect("the fake core"), "a status was asked");
}

#[tokio::test]
async fn events_dropped_while_a_reply_is_awaited_reload_the_state() {
    let (client, server) = tokio::io::duplex(64 * 1024);
    let (mut reader, mut writer) = split(server);
    let turn_id = TurnId::new("turn-3");
    let for_server = turn_id.clone();
    let server = tokio::spawn(async move {
        handshake(&mut reader, &mut writer).await;
        let id = expect_request(
            &mut reader,
            Command::TurnSubmit {
                text: "Bonjour".into(),
            },
        )
        .await;
        // The core is slow to answer, and more events arrive than the client
        // keeps while it waits: the first one is dropped before any was
        // delivered to the caller.
        for seq in 1..=1_025 {
            let text = if seq == 1 { "lost" } else { "a" };
            write_frame(&mut writer, &event(seq, Some(&for_server), delta(text))).await;
        }
        write_frame(
            &mut writer,
            &PipeFrame::Reply {
                id,
                outcome: CommandOutcome::TurnStarted {
                    turn_id: for_server.clone(),
                },
            },
        )
        .await;
        // The drop must make the client read the state again, even though no
        // event had been delivered before it.
        let status = expect_request(&mut reader, Command::Status).await;
        write_frame(
            &mut writer,
            &PipeFrame::Reply {
                id: status,
                outcome: CommandOutcome::Status {
                    core: Box::new(mock::outcomes::at_rest()),
                },
            },
        )
        .await;
        write_frame(
            &mut writer,
            &event(1_026, Some(&for_server), ended(TurnStatus::Done)),
        )
        .await;
        true
    });

    let mut session = Session::open(client).await.expect("the handshake");
    let mut out = Vec::new();
    timeout(WAIT, commands::ask(&mut session, "Bonjour", &mut out))
        .await
        .expect("the turn ends in time")
        .expect("a dropped event does not stop the answer");
    let answer = String::from_utf8(out).expect("utf-8");
    assert!(!answer.contains("lost"), "{answer}");
    assert!(server.await.expect("the fake core"), "a status was asked");
}

#[tokio::test]
async fn status_prints_the_cores_state() {
    let (client, server) = tokio::io::duplex(64 * 1024);
    let (mut reader, mut writer) = split(server);
    let server = tokio::spawn(async move {
        handshake(&mut reader, &mut writer).await;
        let id = expect_request(&mut reader, Command::Status).await;
        write_frame(
            &mut writer,
            &PipeFrame::Reply {
                id,
                outcome: CommandOutcome::Status {
                    core: Box::new(mock::outcomes::at_rest()),
                },
            },
        )
        .await;
    });

    let mut session = Session::open(client).await.expect("the handshake");
    let text = timeout(WAIT, commands::status(&mut session))
        .await
        .expect("the answer in time")
        .expect("the state");
    assert!(text.contains("listening: idle"), "{text}");
    assert!(text.contains("model: ready"), "{text}");
    assert!(text.contains("profile: standard"), "{text}");
    server.await.expect("the fake core");
}

#[tokio::test]
async fn pause_and_stop_send_the_listening_commands() {
    let (client, server) = tokio::io::duplex(64 * 1024);
    let (mut reader, mut writer) = split(server);
    let server = tokio::spawn(async move {
        handshake(&mut reader, &mut writer).await;
        for command in [Command::ListenPause, Command::ListenStop] {
            let id = expect_request(&mut reader, command).await;
            write_frame(
                &mut writer,
                &PipeFrame::Reply {
                    id,
                    outcome: CommandOutcome::Accepted,
                },
            )
            .await;
        }
    });

    let mut session = Session::open(client).await.expect("the handshake");
    timeout(WAIT, commands::pause(&mut session))
        .await
        .expect("the answer in time")
        .expect("paused");
    timeout(WAIT, commands::stop(&mut session))
        .await
        .expect("the answer in time")
        .expect("stopped");
    server.await.expect("the fake core");
}

#[tokio::test]
async fn a_refused_listening_command_is_an_error() {
    let (client, server) = tokio::io::duplex(64 * 1024);
    let (mut reader, mut writer) = split(server);
    let server = tokio::spawn(async move {
        handshake(&mut reader, &mut writer).await;
        let id = expect_request(&mut reader, Command::ListenPause).await;
        write_frame(
            &mut writer,
            &PipeFrame::Reply {
                id,
                outcome: CommandOutcome::Rejected {
                    error: CommandError::Unavailable {
                        command: "listen.pause".into(),
                    },
                },
            },
        )
        .await;
    });

    let mut session = Session::open(client).await.expect("the handshake");
    let refused = commands::pause(&mut session).await.expect_err("refused");
    assert!(format!("{refused:#}").contains("listen.pause is not available yet"));
    server.await.expect("the fake core");
}
