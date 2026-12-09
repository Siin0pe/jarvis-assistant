//! The speaker's synthesis and playback threads run above other programs,
//! as far as the system allows (ADR-0032, ADR-0035): each fake reads its
//! thread's priority back from the system.

use std::sync::mpsc::{self, Sender};
use std::time::Duration;

use jarvis_protocol::{Lang, TurnId};
use jarvis_voice::{
    AudioOutput, OutputError, Priority, Speaker, SpeakerSettings, Speech, SystemPriority,
    ThreadPriority, TtsEngine, TtsError,
};
use tokio_util::sync::CancellationToken;

/// Which thread read its priority.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Thread {
    Synthesis,
    Playback,
}

struct Engine(Sender<(Thread, Priority)>);

#[expect(clippy::unwrap_used, reason = "test fake")]
impl TtsEngine for Engine {
    fn synthesize(&mut self, _text: &str, _lang: Lang) -> Result<Speech, TtsError> {
        let priority = SystemPriority.current().unwrap();
        self.0.send((Thread::Synthesis, priority)).unwrap();
        Ok(Speech {
            samples: vec![0.5; 10],
            sample_rate: 1_000,
        })
    }
}

struct Output(Sender<(Thread, Priority)>);

#[expect(clippy::unwrap_used, reason = "test fake")]
impl AudioOutput for Output {
    fn play(&mut self, _speech: &Speech, _stop: &CancellationToken) -> Result<(), OutputError> {
        let priority = SystemPriority.current().unwrap();
        self.0.send((Thread::Playback, priority)).unwrap();
        Ok(())
    }
}

#[test]
fn the_synthesis_and_playback_threads_are_raised() {
    // What a raised thread obtains on this machine: a test of the priority
    // module checks it against the system's rules.
    let raised = std::thread::spawn(|| SystemPriority.raise_current().unwrap())
        .join()
        .unwrap();
    let (sender, read) = mpsc::channel();
    let speaker = Speaker::start(
        Box::new(Engine(sender.clone())),
        Box::new(Output(sender)),
        &SpeakerSettings::default(),
        std::sync::Arc::new(jarvis_voice::clock::SystemClock::start()),
        |_| {},
    )
    .unwrap();
    let turn = TurnId::new("t");
    speaker
        .speak("Bonjour.".to_owned(), turn.clone(), Lang::Fr)
        .unwrap();
    speaker.end_turn(turn).unwrap();
    let mut seen = Vec::new();
    for _ in 0..2 {
        seen.push(read.recv_timeout(Duration::from_secs(5)).unwrap());
    }
    seen.sort_by_key(|(thread, _)| *thread == Thread::Playback);
    assert_eq!(
        seen,
        [
            (Thread::Synthesis, raised.after),
            (Thread::Playback, raised.after)
        ]
    );
    speaker.shutdown();
}
