# ADR-0158: The music is driven through the system's media controls, not Spotify's API

- Status: Proposed
- Date: 2026-12-25
- The claim phrases of its consequences are superseded by [ADR-0223](ADR-0223-an-answer-is-never-judged-by-its-words.md)
- Tickets: JAR-534, JAR-553
- Its choice of player (point 4) is superseded by [ADR-0200](ADR-0200-player-meant-by-its-exact-name.md)

## Context

« Change de musique sur Spotify » had no tool. Two ways exist: the media controls of the system, which a player registers with, and Spotify's Web API. The project must stay free, keep no secret in the repository, and work for whoever installs it. The comparison and what was tried are in [research/music.md](../research/music.md).

## Decision

1. **The media controls of the system**: Windows' `GlobalSystemMediaTransportControlsSessionManager`, MPRIS on Linux. They need no account and no network, and work with every player that registers, browsers included.
2. **Spotify's API is not used.** Since 2026-12-08 an application that serves more than its owner and five users needs a registered business, verified by Spotify, and the player commands need Spotify Premium. Looking for a song, an artist or a playlist stays out of reach; the tool's description tells the model to say so.
3. **`nowplaying` 0.1 (MIT) reaches both systems**, in one module of the plugin (`players/system.rs`), behind the `Players` trait. It shares the `windows` 0.62 and `zbus` 5 of the lock file. It is young: one publisher, whose crates.io account and two releases date from 2026-08-25, 262 downloads. Its sources were read whole: no network, no file, no process, no build script, and `unsafe` on macOS only. The exact version is pinned, so an update is read before it is taken. The trait lets another library or our own code take its place, in that one file, should it be abandoned.
4. **A plugin of its own, `jarvis.music`**, on by default and shipped: `music.playing`, `music.play`, `music.pause`, `music.next`, `music.previous`, the last four with an optional `player`. With no name, « pause » is for every player that plays; « next » and « previous » for the first that plays and allows them, and for the first that is paused only when nothing plays; « play » starts the first that is paused, and when something plays already it starts nothing and names those that are paused, so that no two sounds mix unasked.
5. **A change is said only once the player shows it.** A player accepts a command before it does it, so the plugin reads it at each change the system tells of, and every 500 ms besides (a player started again is no longer followed by the crate), until the new song and state hold for 250 ms. A state the player does not give, as Windows' « changing », is never read as a pause. It gives up after 3 s with « no change », and after 25 s in all.
6. **A title and a player's name are text from outside** (ADR-0030): one line, 200 characters at most, the title quoted, and every tool is `untrustedOutput`.

## Consequences

- No protocol change and nothing in the system prompt; five short tools more in the request while the plugin is on.
- A player closed, or that never registered, is not seen: Jarvis says that none is open.
- « Précédent » in the middle of a song may start it again; Jarvis says so, after the 3 s. « Next » that only goes back to the start is not said done: the next song may still be loading.
- The crate knows a Windows session by its application alone. If one application has two, a command reaches the first; the plugin then answers « no change » rather than « paused » while the other plays.
- Firefox gives an identifier made of digits on Windows, shown as « The player »; a Store application called « App » is shown by its package's name. Asked for a player it does not find, YouTube included, Jarvis lists the open ones and says that a site plays in the browser.
- The crate reads the players one after the other, with no time limit: one that hangs makes every tool answer « no answer » after 5 s, until it is closed.
- On Linux, the crate's watch on a player seems never to end when the player quits: a small leak per player, until the plugin stops.
- macOS: the crate goes through a private framework of Apple's; never run.
- The model sometimes says « je remets la chanson précédente » and calls nothing (6 of 24 music requests of the tools bench): the core's common list of claims (`claims/phrases.rs`) has six phrases of this kind, so it is asked again, then told honestly as not done. With no call there is no result of a tool to compare the answer with. A few phrases, and not a grammar of the music: another wording passes, and JAR-635 looks at the general case.
- A sentence about music given to correct (« corrige cette phrase : je passe a la chanson suivante ») may make the model call `music.next`, as a sentence about a reminder may make it create one. No rule tells such a text from an order: word lists blocked real orders that came after the text (« … et envoie-le à Marie »), which costs more than a song skipped. When the model corrects or translates the sentence rightly with no call, the answer may read as one of the six phrases, as « je lance… » already does: it is asked again, which may call the tool, then followed or replaced by « Je ne l'ai pas encore fait. ».
- JAR-553's reflexes (pause and next without the model, JAR-532) are not done here.

## Considered and rejected

- **`mpris` (Linux) and `win-gsmtc` (Windows)**: one library per system; `win-gsmtc` has had no release since 2023 and only reads.
- **`playwire`, `souvlaki`**: they publish one's own player to the system, and control no other.
- **`nowhear`, `mediacollector`**: they read and do not control.
- **`smtc-suite`**: Windows only, with sound capture besides.
- **The multimedia keys**: they reach whichever player takes them, with no answer to check.

## Sources

- [GlobalSystemMediaTransportControlsSessionManager](https://learn.microsoft.com/en-us/uwp/api/windows.media.control.globalsystemmediatransportcontrolssessionmanager), [`nowplaying`](https://docs.rs/nowplaying).
- Spotify: [updates of 2026-12-08](https://developer.spotify.com/blog/2026-12-08-updates-to-spotify-for-developers), [access tiers](https://developer.spotify.com/personal/documentation/web-api/concepts/access-tiers), [control playback](https://developer.spotify.com/personal/documentation/web-api/tutorials/control-playback).
