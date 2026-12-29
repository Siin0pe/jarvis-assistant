//! The system's players, through `nowplaying`: the media controls of Windows
//! and MPRIS on Linux.

use std::fmt;

use nowplaying::{MediaController, MediaEventReceiver, MediaSession, MediaSource, PlaybackStatus};
use tokio::sync::OnceCell;

use crate::action::Action;
use crate::error::MusicError;
use crate::player::{Player, State, Track, one_line};
use crate::players::contract::{Changes, Followed, Players};

/// The players the system lists.
#[derive(Default)]
pub struct SystemPlayers {
    /// Opened at the first call, then kept: on Linux each controller leaves
    /// a task that follows the players.
    controller: OnceCell<MediaController>,
}

impl fmt::Debug for SystemPlayers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SystemPlayers").finish_non_exhaustive()
    }
}

impl SystemPlayers {
    async fn controller(&self) -> Result<&MediaController, MusicError> {
        self.controller
            .get_or_try_init(MediaController::new)
            .await
            .map_err(system)
    }
}

impl Players for SystemPlayers {
    type Changes = SystemChanges;

    async fn open(&self) -> Result<Vec<Player>, MusicError> {
        let controller = self.controller().await?;
        let current = controller.current().await.map_err(system)?;
        let sessions = controller.sessions().await.map_err(system)?;
        Ok(first(sessions, current.as_ref())
            .into_iter()
            .map(player)
            .collect())
    }

    async fn changes(&self) -> Result<Self::Changes, MusicError> {
        let events = self.controller().await?.subscribe().await;
        events.map(SystemChanges).map_err(system)
    }

    async fn ask(&self, player: &Player, action: Action) -> Result<(), MusicError> {
        let controller = self.controller().await?;
        match action {
            Action::Play => controller.play(&player.id).await,
            Action::Pause => controller.pause(&player.id).await,
            Action::Next => controller.next(&player.id).await,
            Action::Previous => controller.previous(&player.id).await,
        }
        .map_err(|error| refusal(error, player, action))
    }
}

/// The changes the system tells of.
#[derive(Debug)]
pub struct SystemChanges(MediaEventReceiver);

impl Changes for SystemChanges {
    async fn next(&mut self) -> Followed {
        match self.0.recv().await {
            Some(_event) => Followed::Changed,
            None => Followed::Ended,
        }
    }
}

/// A refusal of the system itself.
#[expect(
    clippy::needless_pass_by_value,
    reason = "taken by value for `map_err`"
)]
fn system(error: nowplaying::Error) -> MusicError {
    MusicError::System(error.to_string())
}

/// What a player is called when the system gives no name for it.
const NAMELESS: &str = "The player";

/// The name to show. On Windows, Firefox's identifier is only digits, a hash
/// of its folder, which nobody would understand said aloud, and a Store
/// application is often called « App » in its own package
/// (`Mozilla.Firefox_n80bbvh6b1yt2!App`): the package says which it is.
fn shown(source: MediaSource) -> String {
    let package = source
        .id
        .strip_suffix("!App")
        .and_then(|package| package.split('_').next())
        .and_then(|name| name.rsplit('.').next())
        .map(str::to_owned);
    package
        .or(source.name)
        .and_then(|name| one_line(&name))
        .filter(|name| !is_hash(name))
        .unwrap_or_else(|| NAMELESS.to_owned())
}

/// Whether `name` is a hash in hexadecimal: with a digit, as `deadbeef` is a
/// player.
fn is_hash(name: &str) -> bool {
    name.chars().all(|letter| letter.is_ascii_hexdigit())
        && name.chars().any(|letter| letter.is_ascii_digit())
}

/// `sessions` with `current` first, the others in the system's order.
fn first(mut sessions: Vec<MediaSession>, current: Option<&MediaSession>) -> Vec<MediaSession> {
    sessions.sort_by_key(|session| current.is_none_or(|current| current.id != session.id));
    sessions
}

/// Why `player` was not asked for `action`.
fn refusal(error: nowplaying::Error, player: &Player, action: Action) -> MusicError {
    match error {
        nowplaying::Error::SessionNotFound { .. } => MusicError::Closed(player.name.clone()),
        nowplaying::Error::UnsupportedOperation { .. } => MusicError::NotAllowed {
            player: player.name.clone(),
            action,
        },
        other => system(other),
    }
}

/// A session as the plugin reads it.
fn player(session: MediaSession) -> Player {
    Player {
        name: shown(session.source),
        state: match session.playback.status {
            PlaybackStatus::Playing => State::Playing,
            PlaybackStatus::Paused | PlaybackStatus::Stopped => State::Paused,
            PlaybackStatus::Unknown => State::Unknown,
        },
        position_ms: session.playback.position_ms,
        track: session.track.and_then(|track| {
            Track::new(
                &track.title,
                track.artist.as_deref(),
                track.album.as_deref(),
            )
        }),
        id: session.id,
    }
}

#[cfg(test)]
mod tests {
    use nowplaying::PlaybackState;

    use super::{
        Action, MediaSession, MediaSource, MusicError, NAMELESS, PlaybackStatus, State, first,
        player, refusal, shown,
    };

    fn session(id: &str, status: PlaybackStatus) -> MediaSession {
        MediaSession {
            id: id.to_owned(),
            source: MediaSource {
                id: id.to_owned(),
                name: Some(id.to_owned()),
            },
            track: None,
            playback: PlaybackState {
                status,
                ..PlaybackState::default()
            },
        }
    }

    #[test]
    fn the_current_session_comes_first() {
        let paused = |id| session(id, PlaybackStatus::Paused);
        let sessions = vec![paused("A"), paused("B"), paused("C")];
        let ids: Vec<String> = first(sessions, Some(&paused("C")))
            .into_iter()
            .map(|session| session.id)
            .collect();
        assert_eq!(ids, ["C", "A", "B"]);
    }

    /// Windows says « changing » between two songs: that is no pause.
    #[test]
    fn a_state_the_player_does_not_say_is_not_a_pause() {
        let state = |status| player(session("Spotify", status)).state;
        assert_eq!(state(PlaybackStatus::Playing), State::Playing);
        assert_eq!(state(PlaybackStatus::Stopped), State::Paused);
        assert_eq!(state(PlaybackStatus::Unknown), State::Unknown);
    }

    #[test]
    fn a_refusal_says_which_it_is() {
        let spotify = player(session("Spotify", PlaybackStatus::Playing));
        let refused = |error| refusal(error, &spotify, Action::Next);
        assert_eq!(
            refused(nowplaying::Error::UnsupportedOperation { operation: "next" }),
            MusicError::NotAllowed {
                player: "Spotify".to_owned(),
                action: Action::Next,
            }
        );
        assert_eq!(
            refused(nowplaying::Error::SessionNotFound { id: "x".to_owned() }),
            MusicError::Closed("Spotify".to_owned())
        );
    }

    #[test]
    fn a_player_name_is_one_line_and_never_a_hash() {
        let named = |id: &str, name: Option<&str>| {
            shown(MediaSource {
                id: id.to_owned(),
                name: name.map(str::to_owned),
            })
        };
        assert_eq!(named("Spotify.exe", Some("Spotify")), "Spotify");
        assert_eq!(named("bad", Some("Bad\n\nname")), "Bad name");
        assert_eq!(
            named("0123456789ABCDEF", Some("0123456789ABCDEF")),
            NAMELESS
        );
        assert_eq!(named("deadbeef.exe", Some("deadbeef")), "deadbeef");
        assert_eq!(named("x", None), NAMELESS);
    }

    #[test]
    fn a_store_application_is_named_by_its_package() {
        let named = |id: &str, name: &str| {
            shown(MediaSource {
                id: id.to_owned(),
                name: Some(name.to_owned()),
            })
        };
        assert_eq!(named("Mozilla.Firefox_n80bbvh6b1yt2!App", "App"), "Firefox");
        assert_eq!(
            named("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify", "Spotify"),
            "Spotify"
        );
    }
}
