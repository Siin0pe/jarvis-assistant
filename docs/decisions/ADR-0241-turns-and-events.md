# ADR-0241: Turns and events

## Decision

One turn at a time. A new request closes the old turn at once, and what it sends late is ignored. Every queue is bounded, with a planned behaviour when full; the one exception is the voice's events. A subscriber that falls behind knows it and reloads the state. A slow turn is only shown, with no fixed phrase.

## Why

A single turn keeps the screen, the voice and the card about the same request. An unbounded queue turns a slow reader into a memory leak.

## Safeguards

- « Stop » cuts the voice and the turn without waiting for the model.
- A cancelled turn's card is closed and runs nothing.
- The voice never waits on the core to be silenced.
