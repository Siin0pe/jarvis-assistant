//! A player of the tests, which takes a command as a real one does: late, in
//! pieces, or not at all.

use std::sync::Arc;
use std::time::Duration;

use parking_lot::Mutex;
use tokio::sync::watch;
use tokio::time::sleep;

use crate::action::Action;
use crate::error::MusicError;
use crate::player::{Player, State, Track};
use crate::players::contract::{Changes, Followed, Players};

/// A song of the test's band.
pub(crate) fn song(title: &str) -> Track {
    Track::new(title, Some("Band"), None).expect("a title")
}

/// How the player takes a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Takes {
    /// Does it a moment later, the new title before its artist.
    Late,
    /// The same, paused for a while between the two songs.
    Dips,
    /// Says yes and does nothing.
    Ignores,
    /// Goes back to the start of the same song, and plays on.
    Restarts,
    /// Pauses instead of skipping, its position then a little behind.
    Pauses,
    /// Goes a little back in the same song, as a computed position does.
    Slips,
    /// Says yes, then the system gives no player any more.
    Breaks,
    /// Says yes, then closes.
    Closes,
    /// Never answers.
    Hangs,
    /// Refuses, as in an advertisement.
    Refuses,
}

/// How long the player takes to do it.
const LATE: Duration = Duration::from_millis(400);

/// Between two pieces of the new song: its title, then its artist.
const PIECE: Duration = Duration::from_millis(200);

/// How long a song is paused before the next one plays, for [`Takes::Dips`].
const DIP: Duration = Duration::from_millis(900);

#[derive(Debug)]
struct Inside {
    songs: Vec<Track>,
    at: usize,
    /// `None` once closed.
    player: Option<Player>,
    /// A video in the browser the system puts forward, which has no next one.
    video: Option<Player>,
    /// Whether the browser plays a second video, under the same id.
    twin: bool,
    asked: Vec<Action>,
    broken: bool,
}

/// A computer with a player open, Spotify, and perhaps a video beside it.
#[derive(Debug, Clone)]
pub(crate) struct Desk {
    inside: Arc<Mutex<Inside>>,
    changed: Arc<watch::Sender<()>>,
    takes: Takes,
}

impl Desk {
    /// Spotify playing the song `at` of `songs`.
    pub(crate) fn playing(songs: &[Track], at: usize) -> Self {
        Self {
            inside: Arc::new(Mutex::new(Inside {
                songs: songs.to_vec(),
                at,
                player: Some(Player {
                    id: "Spotify.exe".to_owned(),
                    name: "Spotify".to_owned(),
                    state: State::Playing,
                    position_ms: 60_000,
                    track: songs.get(at).cloned(),
                }),
                video: None,
                twin: false,
                asked: Vec::new(),
                broken: false,
            })),
            changed: Arc::new(watch::Sender::new(())),
            takes: Takes::Late,
        }
    }

    /// A video plays too.
    pub(crate) fn beside_a_video(self) -> Self {
        self.inside.lock().video = Some(Player {
            id: "Chrome".to_owned(),
            name: "Chrome".to_owned(),
            state: State::Playing,
            position_ms: 0,
            track: Some(song("Video")),
        });
        self
    }

    /// The browser plays a second video, which no command reaches: the system
    /// gives both one id.
    pub(crate) fn twice(self) -> Self {
        self.inside.lock().twin = true;
        self
    }

    /// The same, that takes a command as `takes`.
    pub(crate) fn that(mut self, takes: Takes) -> Self {
        self.takes = takes;
        self
    }

    /// Spotify is in this state, whoever put it there.
    pub(crate) fn set(&self, state: State) {
        self.change(|player| player.state = state);
    }

    /// Spotify is at this place of its song.
    pub(crate) fn seek(&self, position_ms: u64) {
        self.change(|player| player.position_ms = position_ms);
    }

    /// What was asked, in order, the video's commands included.
    pub(crate) fn asked(&self) -> Vec<Action> {
        self.inside.lock().asked.clone()
    }

    fn change(&self, change: impl FnOnce(&mut Player)) {
        if let Some(player) = &mut self.inside.lock().player {
            change(player);
        }
        self.changed.send_replace(());
    }

    /// Does `action` as Spotify does, the title first.
    async fn does(self, action: Action) {
        sleep(LATE).await;
        match action {
            Action::Play => self.set(State::Playing),
            Action::Pause => self.set(State::Paused),
            Action::Next | Action::Previous => {
                let new = {
                    let mut inside = self.inside.lock();
                    inside.at = if action == Action::Next {
                        inside.at + 1
                    } else {
                        inside.at - 1
                    };
                    inside.songs.get(inside.at).cloned()
                };
                self.change(|player| {
                    player.position_ms = 0;
                    player.track = Track::new("Loading", None, None);
                });
                sleep(PIECE).await;
                self.change(|player| player.track = Track::new("Two", None, None));
                sleep(PIECE).await;
                if self.takes == Takes::Dips {
                    self.change(|player| {
                        player.state = State::Paused;
                        player.track.clone_from(&new);
                    });
                    sleep(DIP).await;
                    self.set(State::Playing);
                }
                self.change(|player| player.track = new);
            }
        }
    }

    /// Goes back to 0, then plays past where it was.
    async fn restarts(self) {
        self.seek(0);
        sleep(PIECE).await;
        self.seek(120_000);
    }
}

impl Players for Desk {
    type Changes = watch::Receiver<()>;

    fn open(&self) -> impl Future<Output = Result<Vec<Player>, MusicError>> {
        let inside = self.inside.lock();
        if inside.broken {
            return std::future::ready(Err(MusicError::System("broken".to_owned())));
        }
        let twin = inside.video.clone().filter(|_video| inside.twin);
        let twin = twin.map(|video| Player {
            state: State::Playing,
            ..video
        });
        let open = inside
            .video
            .iter()
            .chain(&twin)
            .chain(&inside.player)
            .cloned()
            .collect();
        std::future::ready(Ok(open))
    }

    fn changes(&self) -> impl Future<Output = Result<Self::Changes, MusicError>> {
        std::future::ready(Ok(self.changed.subscribe()))
    }

    async fn ask(&self, player: &Player, action: Action) -> Result<(), MusicError> {
        let refused = Err(MusicError::NotAllowed {
            player: player.name.clone(),
            action,
        });
        {
            let mut inside = self.inside.lock();
            if let Some(video) = &mut inside.video
                && video.id == player.id
            {
                video.state = match action {
                    Action::Play => State::Playing,
                    Action::Pause => State::Paused,
                    Action::Next | Action::Previous => return refused,
                };
                inside.asked.push(action);
                return Ok(());
            }
            inside.asked.push(action);
        }
        match self.takes {
            Takes::Late | Takes::Dips => drop(tokio::spawn(self.clone().does(action))),
            Takes::Ignores => {}
            Takes::Restarts => drop(tokio::spawn(self.clone().restarts())),
            Takes::Slips => self.seek(56_000),
            Takes::Pauses => self.change(|player| {
                player.state = State::Paused;
                player.position_ms = 0;
            }),
            Takes::Breaks => self.inside.lock().broken = true,
            Takes::Closes => {
                self.inside.lock().player = None;
                self.changed.send_replace(());
            }
            Takes::Hangs => std::future::pending().await,
            Takes::Refuses => return refused,
        }
        Ok(())
    }
}

impl Changes for watch::Receiver<()> {
    async fn next(&mut self) -> Followed {
        match self.changed().await {
            Ok(()) => Followed::Changed,
            Err(_closed) => Followed::Ended,
        }
    }
}
