//! The commands over a player of the test.

use super::{
    ANSWER_WAIT, Action, CHANGE_WAIT, Duration, Instant, MusicError, PLAYERS_MAX, Player, Players,
    State, act, left_out, playing, started_again,
};
use crate::players::fake::{Desk, Takes, song};

#[tokio::test(start_paused = true)]
async fn the_song_said_is_the_new_one_whole() {
    let desk = Desk::playing(&[song("One"), song("Two")], 0);
    let start = Instant::now();
    assert_eq!(
        act(&desk, Action::Next, None).await,
        Ok("Done. Spotify is playing: \"Two\" by \"Band\".".to_owned())
    );
    assert_eq!(desk.asked(), [Action::Next]);
    // As soon as it settled, not at the end of the wait.
    assert!(start.elapsed() < CHANGE_WAIT / 2, "{:?}", start.elapsed());
}

#[tokio::test(start_paused = true)]
async fn a_player_that_does_nothing_is_never_said_to_have_done_it() {
    for action in [Action::Pause, Action::Next, Action::Previous] {
        let desk = Desk::playing(&[song("One"), song("Two")], 0).that(Takes::Ignores);
        assert_eq!(
            act(&desk, action, None).await,
            Err(MusicError::NoChange {
                player: "Spotify".to_owned(),
                action,
            })
        );
    }
}

/// « Précédent » in the middle of a song starts it again, and it is already
/// further than it was when the wait ends.
#[tokio::test(start_paused = true)]
async fn a_song_started_again_is_not_said_to_be_another() {
    let desk = Desk::playing(&[song("One"), song("Two")], 1).that(Takes::Restarts);
    assert_eq!(
        act(&desk, Action::Previous, None).await,
        Ok(
            "Back to the start of the same song. Spotify is playing: \"Two\" by \"Band\"."
                .to_owned()
        )
    );
}

#[tokio::test(start_paused = true)]
async fn a_player_that_hangs_is_given_up() {
    let desk = Desk::playing(&[song("One")], 0).that(Takes::Hangs);
    let start = Instant::now();
    assert_eq!(
        act(&desk, Action::Pause, None).await,
        Err(MusicError::NoAnswer)
    );
    assert_eq!(start.elapsed(), ANSWER_WAIT);
}

#[tokio::test(start_paused = true)]
async fn a_refusal_is_the_players() {
    let desk = Desk::playing(&[song("One"), song("Two")], 0).that(Takes::Refuses);
    let refused = act(&desk, Action::Next, None).await.expect_err("refused");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&refused.to_string()).expect("fields"),
        serde_json::json!({
            "done": false, "reason": "not_allowed", "player": "Spotify",
            "action": "skip to the next song",
        })
    );
}

/// No player is tried after another: two could be meant, none is asked.
#[tokio::test(start_paused = true)]
async fn a_command_two_players_could_take_lists_them_and_asks_none() {
    let desk = Desk::playing(&[song("One"), song("Two")], 0).beside_a_video();
    for action in [Action::Next, Action::Previous] {
        assert_eq!(
            act(&desk, action, None).await,
            Err(MusicError::Several(vec![
                "Chrome".to_owned(),
                "Spotify".to_owned(),
            ]))
        );
    }
    assert_eq!(desk.asked(), []);
    assert_eq!(
        act(&desk, Action::Next, Some("Spotify")).await,
        Ok("Done. Spotify is playing: \"Two\" by \"Band\".".to_owned())
    );
}

/// Neither « play » nor a skip takes the first of two paused players, and a
/// name two players bear does not pick one of them.
#[tokio::test(start_paused = true)]
async fn the_first_of_several_players_is_never_taken() {
    let player = |id: &str, name: &str| Player {
        id: id.to_owned(),
        name: name.to_owned(),
        state: State::Paused,
        position_ms: 0,
        track: None,
    };
    let both = |first: &str, second: &str| {
        Err(MusicError::Several(vec![
            first.to_owned(),
            second.to_owned(),
        ]))
    };
    let two = Many::of(vec![player("a", "Chrome"), player("b", "Spotify")]);
    for action in [Action::Play, Action::Next, Action::Previous] {
        assert_eq!(act(&two, action, None).await, both("Chrome", "Spotify"));
    }
    assert_eq!(
        act(&two, Action::Pause, None).await,
        Ok("Chrome, Spotify were already paused.".to_owned())
    );
    let namesakes = Many::of(vec![player("a", "Chrome"), player("b", "Chrome")]);
    for action in [Action::Play, Action::Pause, Action::Next] {
        assert_eq!(
            act(&namesakes, action, Some("chrome")).await,
            both("Chrome", "Chrome")
        );
    }
}

/// An empty name is no name: « pause » is still for all that plays.
#[tokio::test(start_paused = true)]
async fn an_empty_name_is_no_name() {
    let desk = Desk::playing(&[song("One")], 0).beside_a_video();
    assert_eq!(
        act(&desk, Action::Pause, Some(" ")).await,
        Ok("Chrome is paused. Spotify is paused.".to_owned())
    );
}

/// « Pause » twice must not play it again.
#[tokio::test(start_paused = true)]
async fn what_is_already_so_is_not_asked() {
    let desk = Desk::playing(&[song("One")], 0);
    assert_eq!(
        act(&desk, Action::Play, None).await,
        Ok("Spotify was already playing.".to_owned())
    );
    desk.set(State::Paused);
    assert_eq!(
        act(&desk, Action::Pause, None).await,
        Ok("Spotify was already paused.".to_owned())
    );
    assert_eq!(desk.asked(), []);
}

/// « Pause » is for all that is heard: stopping one of two leaves the noise.
#[tokio::test(start_paused = true)]
async fn pause_stops_all_that_plays() {
    let desk = Desk::playing(&[song("One")], 0).beside_a_video();
    assert_eq!(
        act(&desk, Action::Pause, None).await,
        Ok("Chrome is paused. Spotify is paused.".to_owned())
    );
}

#[tokio::test(start_paused = true)]
async fn a_player_that_does_not_pause_is_said_beside_those_that_do() {
    let desk = Desk::playing(&[song("One")], 0)
        .beside_a_video()
        .that(Takes::Refuses);
    assert_eq!(
        act(&desk, Action::Pause, None).await,
        Ok(format!(
            "Chrome is paused. Not paused: {}",
            MusicError::NotAllowed {
                player: "Spotify".to_owned(),
                action: Action::Pause,
            }
        ))
    );
}

/// « Remets la musique » with a video on: neither « it plays already », which
/// is not what was asked, nor two sounds at once.
#[tokio::test(start_paused = true)]
async fn play_starts_nothing_beside_what_plays_unless_named() {
    let desk = Desk::playing(&[song("One")], 0).beside_a_video();
    desk.set(State::Paused);
    assert_eq!(
        act(&desk, Action::Play, None).await,
        Err(MusicError::AlreadyPlaying {
            playing: vec!["Chrome".to_owned()],
            paused: vec!["Spotify".to_owned()],
        })
    );
    assert_eq!(desk.asked(), []);
    assert_eq!(
        act(&desk, Action::Play, Some("Spotify")).await,
        Ok("Spotify is playing again.".to_owned())
    );
}

/// A player that pauses between two songs is not said to be paused.
#[tokio::test(start_paused = true)]
async fn a_pause_between_two_songs_is_not_the_end_state() {
    let desk = Desk::playing(&[song("One"), song("Two")], 0).that(Takes::Dips);
    assert_eq!(
        act(&desk, Action::Next, None).await,
        Ok("Done. Spotify is playing: \"Two\" by \"Band\".".to_owned())
    );
}

/// Paused music stays paused in Spotify when skipped: said as it is.
#[tokio::test(start_paused = true)]
async fn a_song_skipped_while_paused_is_said_paused() {
    let desk = Desk::playing(&[song("One"), song("Two")], 0);
    desk.set(State::Paused);
    assert_eq!(
        act(&desk, Action::Next, None).await,
        Ok("Done. Spotify is paused: \"Two\" by \"Band\".".to_owned())
    );
}

/// A state the player does not say is not a pause: it is asked.
#[tokio::test(start_paused = true)]
async fn a_player_of_unknown_state_is_asked_to_pause() {
    let desk = Desk::playing(&[song("One")], 0);
    desk.set(State::Unknown);
    assert_eq!(
        act(&desk, Action::Pause, None).await,
        Ok("Spotify is paused.".to_owned())
    );
    assert_eq!(desk.asked(), [Action::Pause]);
}

#[tokio::test(start_paused = true)]
async fn a_player_that_closes_after_the_command_is_not_said_untouched() {
    let desk = Desk::playing(&[song("One"), song("Two")], 0).that(Takes::Closes);
    assert_eq!(
        act(&desk, Action::Next, None).await,
        Err(MusicError::Gone("Spotify".to_owned()))
    );
}

/// Windows' position is computed: it steps back with no song started again.
#[tokio::test(start_paused = true)]
async fn a_position_that_slips_is_no_song_started_again() {
    for takes in [Takes::Slips, Takes::Pauses] {
        for action in [Action::Next, Action::Previous] {
            let desk = Desk::playing(&[song("One"), song("Two")], 0).that(takes);
            assert_eq!(
                act(&desk, action, None).await,
                Err(MusicError::NoChange {
                    player: "Spotify".to_owned(),
                    action,
                }),
                "{takes:?}"
            );
        }
    }
}

/// Back at 0 with the same title, the next song may still be loading.
#[tokio::test(start_paused = true)]
async fn next_is_not_done_by_a_song_started_again() {
    let desk = Desk::playing(&[song("One"), song("Two")], 0).that(Takes::Restarts);
    let shown = act(&desk, Action::Next, None).await;
    assert!(
        matches!(shown, Err(MusicError::NoChange { .. })),
        "{shown:?}"
    );
}

/// The command reaches the first of two under one id: the other is heard.
#[tokio::test(start_paused = true)]
async fn an_application_open_twice_is_not_said_paused_while_one_plays() {
    let desk = Desk::playing(&[song("One")], 0).beside_a_video().twice();
    let shown = act(&desk, Action::Pause, Some("Chrome")).await;
    assert!(
        matches!(shown, Err(MusicError::NoChange { .. })),
        "{shown:?}"
    );
}

#[test]
fn the_players_left_out_are_counted() {
    assert_eq!(left_out(PLAYERS_MAX, "listed"), None);
    assert_eq!(
        left_out(PLAYERS_MAX + 1, "listed"),
        Some("1 more not listed.".to_owned())
    );
}

/// Two sessions of one browser: the one that no command reaches is no new
/// song.
#[tokio::test(start_paused = true)]
async fn the_other_session_of_an_application_is_no_new_song() {
    let desk = Desk::playing(&[song("One")], 0).beside_a_video().twice();
    let shown = act(&desk, Action::Next, Some("Chrome")).await;
    assert!(
        matches!(shown, Err(MusicError::NotAllowed { .. })),
        "{shown:?}"
    );
    let twins = |first: State| {
        let player = |state, title| Player {
            id: "Chrome".to_owned(),
            name: "Chrome".to_owned(),
            state,
            position_ms: 0,
            track: Some(song(title)),
        };
        Many::of(vec![player(first, "One"), player(State::Playing, "Other")])
    };
    for first in [State::Playing, State::Unknown, State::Paused] {
        let shown = act(&twins(first), Action::Next, None).await;
        assert!(
            matches!(shown, Err(MusicError::NoChange { .. })),
            "{shown:?}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn a_player_no_longer_read_after_the_command_is_said_asked() {
    let desk = Desk::playing(&[song("One"), song("Two")], 0).that(Takes::Breaks);
    assert_eq!(
        act(&desk, Action::Next, None).await,
        Err(MusicError::Unread("Spotify".to_owned()))
    );
}

#[test]
fn a_song_starts_again_only_by_a_clear_step_back_to_its_start() {
    let after = Duration::from_millis(500);
    assert!(started_again(60_000, 0, after));
    assert!(started_again(2_000, 400, after));
    assert!(started_again(60_000, 1_400, after));
    assert!(!started_again(1_200, 700, after));
    assert!(!started_again(60_000, 50_000, after));
}

/// Players that pause at once, and take any other command without doing it.
#[derive(Debug)]
struct Many(parking_lot::Mutex<Vec<Player>>);

impl Many {
    fn of(players: Vec<Player>) -> Self {
        Self(parking_lot::Mutex::new(players))
    }

    /// One more than are paused or listed at once.
    fn too_many() -> Self {
        let player = |n: usize| Player {
            id: n.to_string(),
            name: format!("Player {n}"),
            state: State::Playing,
            position_ms: 0,
            track: None,
        };
        Self::of((0..=PLAYERS_MAX).map(player).collect())
    }
}

impl Players for Many {
    type Changes = tokio::sync::watch::Receiver<()>;

    fn open(&self) -> impl Future<Output = Result<Vec<Player>, MusicError>> {
        std::future::ready(Ok(self.0.lock().clone()))
    }

    fn changes(&self) -> impl Future<Output = Result<Self::Changes, MusicError>> {
        std::future::ready(Ok(tokio::sync::watch::Sender::new(()).subscribe()))
    }

    fn ask(&self, player: &Player, action: Action) -> impl Future<Output = Result<(), MusicError>> {
        match action {
            Action::Play | Action::Next | Action::Previous => {}
            Action::Pause => {
                let mut players = self.0.lock();
                if let Some(first) = players.iter_mut().find(|one| one.id == player.id) {
                    first.state = State::Paused;
                }
            }
        }
        std::future::ready(Ok(()))
    }
}

#[tokio::test(start_paused = true)]
async fn the_players_past_the_most_are_said_left_out() {
    let players = Many::too_many();
    let listed = playing(&players).await.expect("a list");
    assert!(listed.ends_with("1 more not listed."), "{listed}");
    let paused = act(&players, Action::Pause, None).await.expect("paused");
    assert!(
        paused.ends_with("1 more not asked, they may still play."),
        "{paused}"
    );
}

#[test]
fn a_command_that_did_nothing_is_told_in_fields() {
    let facts = |error: MusicError| {
        serde_json::from_str::<serde_json::Value>(&error.to_string()).expect("fields")
    };
    assert_eq!(
        facts(MusicError::NoPlayer),
        serde_json::json!({ "done": false, "reason": "no_player" })
    );
    assert_eq!(
        facts(MusicError::NoAnswer),
        serde_json::json!({ "done": "unknown", "reason": "no_answer" })
    );
    assert_eq!(
        facts(MusicError::AlreadyPlaying {
            playing: vec!["Chrome".to_owned()],
            paused: vec!["Spotify".to_owned()],
        }),
        serde_json::json!({
            "done": false, "reason": "already_playing",
            "playing": ["Chrome"], "paused": ["Spotify"],
        })
    );
}
