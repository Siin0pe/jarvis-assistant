//! A command and the proof it was done: the player is asked, then read until
//! it shows the change, so Jarvis never announces one that did not happen.

use std::time::Duration;

use futures::future::join_all;
use tokio::time::{Instant, sleep, timeout, timeout_at};

use crate::action::Action;
use crate::error::MusicError;
use crate::player::{Player, State, meant, names};
use crate::players::{Changes as _, Followed, Players};

/// Longest wait for the system or the player to answer one command.
const ANSWER_WAIT: Duration = Duration::from_secs(5);

/// Longest wait for the player to show what it was asked.
const CHANGE_WAIT: Duration = Duration::from_secs(3);

/// A change must still read the same this long after: a player gives the
/// title, the artist and the album of a new song one after the other.
const SETTLED: Duration = Duration::from_millis(250);

/// Read again this often without word of a change: a player started again may
/// send none (its new session is not followed), and MPRIS tells no position.
const READ_AGAIN: Duration = Duration::from_millis(500);

/// Longest a command lasts in all: under the 30 s the host gives a tool, whose
/// own error would say less.
const COMMAND_WAIT: Duration = Duration::from_secs(25);

/// A song has started again when its position went back by this much at least,
/// to this much at most past the time elapsed since the command: Windows'
/// position is computed, and steps back a little by itself.
const RESTART: Duration = Duration::from_secs(1);

/// Players read out by [`playing`], or paused at once, at most.
const PLAYERS_MAX: usize = 5;

/// What each open player plays.
pub(crate) async fn playing(players: &impl Players) -> Result<String, MusicError> {
    let open = answer(players.open()).await?;
    if open.is_empty() {
        return Ok("No player is open: nothing is playing.".to_owned());
    }
    let mut lines: Vec<String> = open
        .iter()
        .take(PLAYERS_MAX)
        .map(|player| format!("{player}."))
        .collect();
    lines.extend(left_out(open.len(), "listed"));
    Ok(lines.join("\n"))
}

/// Says how many of `count` players were not `done`, past [`PLAYERS_MAX`].
fn left_out(count: usize, done: &str) -> Option<String> {
    let more = count.checked_sub(PLAYERS_MAX).filter(|more| *more > 0)?;
    Some(format!("{more} more not {done}."))
}

/// Asks the players the request is about for `action`, and says what they
/// show after. With no name, « pause » is for everything that plays; any
/// other command that could be for several players asks none and lists them.
/// Given up after [`COMMAND_WAIT`].
pub(crate) async fn act(
    players: &impl Players,
    action: Action,
    named: Option<&str>,
) -> Result<String, MusicError> {
    // A model that has no name to give may write an empty one.
    let named = named.map(str::trim).filter(|name| !name.is_empty());
    timeout(COMMAND_WAIT, command(players, action, named))
        .await
        .map_err(|_elapsed| MusicError::NoAnswer)?
}

async fn command(
    players: &impl Players,
    action: Action,
    named: Option<&str>,
) -> Result<String, MusicError> {
    let mut open = answer(players.open()).await?;
    if action != Action::Pause {
        open = reached(open);
    }
    let meant = meant(&open, named)?;
    if named.is_some() {
        only(&meant)?;
    }
    let (paused, active): (Vec<&Player>, Vec<&Player>) = meant
        .into_iter()
        .partition(|player| player.state == State::Paused);
    match action {
        Action::Play => play(players, &active, &paused).await,
        Action::Pause => pause(players, &active, &paused).await,
        Action::Next | Action::Previous => {
            let possible = if active.is_empty() { paused } else { active };
            skip(players, action, only(&possible)?).await
        }
    }
}

/// `players` with one of each id: the system may give one application twice.
fn distinct<'a>(players: &[&'a Player]) -> Vec<&'a Player> {
    let mut distinct: Vec<&Player> = Vec::with_capacity(players.len());
    for &player in players {
        if distinct.iter().all(|first| first.id != player.id) {
            distinct.push(player);
        }
    }
    distinct
}

/// The one player `players` are.
///
/// # Errors
///
/// They are several, or none.
fn only<'a>(players: &[&'a Player]) -> Result<&'a Player, MusicError> {
    match distinct(players).as_slice() {
        [] => Err(MusicError::NoPlayer),
        [one] => Ok(*one),
        several => Err(MusicError::Several(names(several.iter().copied()))),
    }
}

/// Says that `players` were in `state` before being asked.
fn already(players: &[&Player], state: &str) -> String {
    let names = names(distinct(players));
    let was = if names.len() == 1 { "was" } else { "were" };
    format!("{} {was} already {state}.", names.join(", "))
}

/// Plays the one paused player, unless one of `active` plays.
async fn play(
    players: &impl Players,
    active: &[&Player],
    paused: &[&Player],
) -> Result<String, MusicError> {
    let playing: Vec<&Player> = active
        .iter()
        .copied()
        .filter(|player| player.state == State::Playing)
        .collect();
    match (playing.is_empty(), paused) {
        (false, []) => return Ok(already(&playing, "playing")),
        (false, _) => {
            return Err(MusicError::AlreadyPlaying {
                playing: names(playing),
                paused: names(paused.iter().copied()),
            });
        }
        (true, _) => {}
    }
    let before = only(&[paused, active].concat())?;
    let after = ask(players, before, Action::Play).await?;
    Ok(format!("{} is playing again.", after.name))
}

/// Pauses all of `active`. What was paused is said beside what was not.
async fn pause(
    players: &impl Players,
    active: &[&Player],
    paused: &[&Player],
) -> Result<String, MusicError> {
    if active.is_empty() {
        return Ok(already(paused, "paused"));
    }
    let mut done = Vec::new();
    let mut refused = Vec::new();
    // Together: one after the other, slow players would pass the time a tool
    // has.
    let asked = active
        .iter()
        .take(PLAYERS_MAX)
        .map(|before| ask(players, before, Action::Pause));
    for answered in join_all(asked).await {
        match answered {
            Ok(after) => done.push(format!("{} is paused.", after.name)),
            Err(error) => refused.push(error),
        }
    }
    if done.is_empty()
        && let Some(error) = refused.pop()
    {
        return Err(error);
    }
    done.extend(refused.iter().map(|error| format!("Not paused: {error}")));
    done.extend(left_out(active.len(), "asked, they may still play"));
    Ok(done.join(" "))
}

/// Skips in the player `before`; its refusal is the answer.
async fn skip(
    players: &impl Players,
    action: Action,
    before: &Player,
) -> Result<String, MusicError> {
    let after = ask(players, before, action).await?;
    if after.track == before.track {
        Ok(format!("Back to the start of the same song. {after}."))
    } else {
        Ok(format!("Done. {after}."))
    }
}

/// Asks the player `before` for `action`, and gives it once it shows it.
async fn ask<P: Players>(
    players: &P,
    before: &Player,
    action: Action,
) -> Result<Player, MusicError> {
    let mut changes = answer(players.changes()).await?;
    let asked = Instant::now();
    answer(players.ask(before, action)).await?;
    let unread = |_error| MusicError::Unread(before.name.clone());
    let end = Instant::now() + CHANGE_WAIT;
    let mut last: Option<Player> = None;
    let mut position_ms = before.position_ms;
    let mut restarted = false;
    loop {
        let seen = now(players, before, action).await.map_err(unread)?;
        // Paused or changing, Windows gives another position, or none.
        if let Some(seen) = seen.as_ref().filter(|seen| seen.state == before.state) {
            restarted |= started_again(position_ms, seen.position_ms, asked.elapsed());
            position_ms = seen.position_ms;
        }
        let same = seen
            .as_ref()
            .zip(last.as_ref())
            .is_some_and(|(seen, last)| seen.track == last.track && seen.state == last.state);
        let shown = seen
            .as_ref()
            .is_some_and(|seen| shows(action, before, seen));
        last = seen;
        if shown && same {
            break;
        }
        if Instant::now() >= end {
            break;
        }
        if shown {
            // The same twice in a row, or it is still changing.
            sleep(SETTLED).await;
        } else if let Ok(Followed::Ended) =
            timeout_at(end.min(Instant::now() + READ_AGAIN), changes.next()).await
        {
            // Nothing more will be told: read at the same pace.
            sleep(READ_AGAIN).await;
        }
    }
    let last = last.ok_or_else(|| MusicError::Gone(before.name.clone()))?;
    if shows(action, before, &last) || skipped(action, before, &last, restarted) {
        Ok(last)
    } else {
        Err(MusicError::NoChange {
            player: last.name,
            action,
        })
    }
}

/// Whether `after` shows what `action` asked of `before`. A player that
/// played plays the new song too: some pause for a moment in between.
fn shows(action: Action, before: &Player, after: &Player) -> bool {
    match action {
        Action::Play => after.state == State::Playing,
        Action::Pause => after.state == State::Paused,
        Action::Next | Action::Previous => {
            changed(before, after)
                && (after.state == State::Playing || before.state == State::Paused)
        }
    }
}

/// Whether the song was skipped, read at the end only: the new one may stay
/// paused, and the same one may have `restarted`, as « previous » does in the
/// middle of a song. « Next » does not do that: a player back at 0 with the
/// same title is still loading the next one, or repeats this one.
fn skipped(action: Action, before: &Player, after: &Player, restarted: bool) -> bool {
    match action {
        Action::Play | Action::Pause => false,
        Action::Next => changed(before, after),
        Action::Previous => changed(before, after) || restarted,
    }
}

/// Whether the position went from `from_ms` back to the start, in a song that
/// had at most `elapsed` to play since.
fn started_again(from_ms: u64, to_ms: u64, elapsed: Duration) -> bool {
    let to = Duration::from_millis(to_ms);
    to + RESTART <= Duration::from_millis(from_ms) && to <= elapsed + RESTART
}

/// Whether `after` plays another song than `before`.
fn changed(before: &Player, after: &Player) -> bool {
    after.track.is_some() && after.track != before.track
}

/// The player `before` as it is now, `None` once closed. The system may give
/// one application twice under the same id, and a command reaches the first
/// only. That one is read, but for a pause: one that still plays is read
/// first, so that « paused » is never said while it is heard.
async fn now(
    players: &impl Players,
    before: &Player,
    action: Action,
) -> Result<Option<Player>, MusicError> {
    let open = answer(players.open()).await?;
    Ok(open
        .into_iter()
        .filter(|player| player.id == before.id)
        .min_by_key(|player| action == Action::Pause && player.state != State::Playing))
}

/// `open` without the players no command reaches: the second of one id.
fn reached(open: Vec<Player>) -> Vec<Player> {
    let mut reached: Vec<Player> = Vec::with_capacity(open.len());
    for player in open {
        if reached.iter().all(|first| first.id != player.id) {
            reached.push(player);
        }
    }
    reached
}

/// `asked`, given up after [`ANSWER_WAIT`]: a player that hangs answers
/// nothing, and neither the system nor the bus gives up on it soon.
async fn answer<T>(asked: impl Future<Output = Result<T, MusicError>>) -> Result<T, MusicError> {
    timeout(ANSWER_WAIT, asked)
        .await
        .map_err(|_elapsed| MusicError::NoAnswer)?
}

#[cfg(test)]
mod tests;
