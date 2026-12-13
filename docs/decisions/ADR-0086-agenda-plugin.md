# ADR-0086: The agenda plugin reads `.ics` files and a CalDAV calendar, and the server sends the invitations

- Status: Superseded: the agenda is planned as MCP connections to the services people use (Google Agenda, Outlook); `jarvis.agenda` is not in the repository
- Date: 2026-12-13
- Ticket: JAR-31

## Context

`jarvis.agenda` reads the user's planning, creates an event, finds a free period, says each event
aloud before it starts and invites people only after the user agrees (EF-21). Calendars live in
three places on a desktop: `.ics` files, a CalDAV server (Nextcloud, Fastmail, iCloud, Radicale and
most hosted mail services) and Outlook's own store, reached through COM on Windows only.

Reading iCalendar well means time zones (`VTIMEZONE` and IANA names), repeating events
(`RRULE`, `EXDATE`, `RECURRENCE-ID`) and whole-day or floating times. The crates that do it with
`chrono` are refused (`deny.toml`, RUSTSEC-2026-0543); the workspace uses `jiff`.

## Decision

1. **`ical-rs` 0.7 (`ical`, MIT OR Apache-2.0, MSRV 1.89, `jiff`-based)** parses, expands and
   writes iCalendar: `IcalRecurTimeline` expands a series over a window, `tzdb` builds the zones from
   the IANA database `jiff` carries, and its writer escapes text and folds lines (RFC 5545 3.1).
   Its parse errors quote the text, so the plugin reports a fixed reason instead.
2. **The CalDAV client is the plugin's own, over `reqwest` and `quick-xml`**: a `calendar-query`
   `REPORT` with a time range (RFC 4791 7.8) and a `PUT` with `If-None-Match: *` (RFC 4791 5.3.2),
   so an event is never replaced. HTTPS only, plain HTTP on the loopback only, no redirection
   followed (the password would go with it), a bounded answer, a time limit per request.
3. **Two calendars, read together**: the local agenda, one `.ics` file per event or imported calendar
   in the plugin's folder, written once with `persist_noclobber` and never changed; and the CalDAV
   calendar the user sets in « Fonctions » (address, user name, password in the credential store).
   A new event goes to the CalDAV calendar when one is set, else to the local agenda.
4. **Invitations are sent by the CalDAV server** (RFC 6638 server-side scheduling), from the
   `ORGANIZER` (the user's address, a setting) and `ATTENDEE` properties of the event written. The
   plugin sends no mail. The local agenda refuses attendees.
5. **The permission gate asks before each invitation**: `agenda.create` declares `confirm = "invite"`
   and `confirmWhen = "/attendees"`, so a card is shown when the list is not empty and never
   otherwise. No `alwaysAllowBy`: the attendees are a list, and a card's « always » keeps nothing for
   it, so each invitation is asked.
6. **No tool deletes or changes an event.** `agenda.import` copies a file the user names, checked as a
   path by the gate, and leaves it as it is.
7. **Events are said aloud** by a task started in `on_initialized`: at the event's own `VALARM` lead,
   else at the settings' lead (15 minutes, 0 for never), whole-day events never. The calendars are
   read again every 5 minutes, and at once after the plugin adds an event.
8. **Outlook through COM is not read.** It is reached through its CalDAV or `.ics` export; a COM
   reader would be Windows-only code no CI runner can test without Outlook.

## Considered and rejected

- **`icalendar`, `rrule`, `calcard`**: they depend on `chrono`.
- **`libdav`**: its ISC license is not in `deny.toml`'s list, and the two requests the plugin needs
  are a few dozen lines.
- **Sending invitations as mails (iMIP, RFC 6047) from the plugin**: it would need the user's mail
  account in a second plugin, and the CalDAV servers that schedule send them already.
- **A rule « always » on the attendees**: an invitation reaches people outside; each one is asked.

## Consequences

- A CalDAV server without scheduling stores the event and sends no invitation; the event still
  holds the attendees.
- An event created by another device is said aloud within 5 minutes of its creation at worst.
- The plugin is off by default and held back from the installers until it is tried on an
  installed build against a real CalDAV server.

## Sources

- RFC 5545 (iCalendar), RFC 4791 (CalDAV), RFC 6638 (CalDAV scheduling), RFC 4918 (WebDAV).
- `ical-rs` 0.7.3 on docs.rs and its source (`IcalRecurTimeline`, `tzdb`, `IcalParseError`).
