# ADR-0200: A music player is meant by its exact name

- Status: Proposed
- Date: 2026-12-30
- Ticket: JAR-798
- Supersedes: the choice of player in point 4 of [ADR-0158](ADR-0158-music-through-the-systems-media-controls.md)

## Context

A name matched a player when either held the other, so « Google Chrome » meant `Chrome`. With no name, the code took the first paused player for « play », and for « next » tried the players one after the other, saying nothing of those that refused. The developer decided on 30 December 2026 to remove both, with no replacement and no measure.

## Decision

1. **A player is meant by its whole name, case ignored.** Any other name changes nothing and is answered with the open players.
2. **With no name, « pause » is for every player that plays.**
3. **Any other command that could be for several players asks none of them and lists them**: a name two players bear; « next » and « previous » when several play, or when none does and several are paused; « play » when nothing plays and several are open. A player that does not say its state is not a paused one: beside one that plays, it could be meant.
4. **« Play » still starts nothing while something plays**, unless the paused player is named.
5. **A player is asked once, and its refusal is the answer.**

No tool, model call or request is added.

## Consequences

- « Chrome » no longer means « Google Chrome », nor « Edge » `MSEdge`.
- With several players, a command may take one more step.
- Two players of one name, as two the system does not name, cannot be picked by name: only a command with no name reaches them.

## Rejected

- **Players with identifiers and a target in the schema**: the ticket asks for the exact name.

## Sources

- JAR-798.
- [ADR-0158](ADR-0158-music-through-the-systems-media-controls.md).
