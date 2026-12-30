# ADR-0203: llama-server's error is shown as it is

- Status: Proposed
- Date: 2026-12-30
- Ticket: JAR-751
- Supersedes: in [ADR-0070](ADR-0070-llama-server-cuda-sidecar.md), the sentence about the driver put in the `down` reason (« A card or a driver that cannot run it », and its consequence)

## Context

When llama-server exited, `jarvis-model` looked for Windows loader statuses and fragments of CUDA messages in its exit status and last error line, and put « the NVIDIA graphics driver is missing or too old » ahead of the reason. The cause was guessed from a list of texts.

## Decision

The `down` reason is Jarvis's line about the exit, the status and the last error line of llama-server, with no cause added. The error line still reaches that reason only, never a log (ADR-0013). The detection of the card and its minimum driver version are unchanged.

## Consequences

- A driver too old gives the raw error, with no advice, in the `down` reason. `jarvis-cli` prints that reason; the app's screens show their own message for `down`, not the reason. The machine step of the first launch still says that the driver is older than the minimum.

## Rejected

- **Comparing the driver's version when the server exits**: the developer decided to remove the sentence without replacement or measure (2026-12-30).
