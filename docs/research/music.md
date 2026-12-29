# Driving the music

Checked on 2026-12-25 for JAR-534. The choice is [ADR-0158](../decisions/ADR-0158-music-through-the-systems-media-controls.md).

| | Media controls of the system | Spotify's Web API |
|---|---|---|
| Players | every one that registers, browsers included | Spotify |
| Play, pause, next, previous, title | yes, each when the player allows it | yes |
| Look for a song, a playlist | no | yes |
| Account | none | Spotify Premium, for the user and the application's owner |
| Who can use it | everyone | the owner and five users (Personal); everyone needs a registered business, verified (Business) |
| Network, secret | none | Internet, a sign-in per user |

Confirmed in the documentation: Windows' interface exists since Windows 10 1809 ([Microsoft](https://learn.microsoft.com/en-us/uwp/api/windows.media.control.globalsystemmediatransportcontrolssessionmanager)); Spotify's tiers ([access tiers](https://developer.spotify.com/personal/documentation/web-api/concepts/access-tiers), [updates of 2026-12-08](https://developer.spotify.com/blog/2026-12-08-updates-to-spotify-for-developers)) and its Premium rule ([control playback](https://developer.spotify.com/personal/documentation/web-api/tutorials/control-playback)).

Caution: Microsoft's page names a `globalMediaControl` capability, which only a packaged application declares; whether Jarvis, not packaged, needs anything is settled by the try on Windows.

## Tried

- **Linux, media controls**: the plugin's program, over MCP, against two test players on a real D-Bus session. Title, next, previous, pause of both at once, play beside one that plays, a player named, one not open, one that refuses to skip, one restarted between two commands, none open and no session bus all answered as expected; a command took about 0.3 to 0.5 s, its 250 ms of settling included. No real player was tried.
- **Windows, media controls**: to try with Spotify and a browser.
- **Spotify's API**: not tried. It needs a Premium account and an application registered in someone's name, and its Personal tier already rules it out for Jarvis's users.

## Lead

To prototype: a user who has Premium could register a Personal application of their own and give its identifier to Jarvis, which would allow a search. Many steps for the user, and one application per person.
