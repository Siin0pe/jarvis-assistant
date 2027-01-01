# ADR-0234: Systems

## Decision

Windows is the reference. Linux is built and tested in CI. macOS is not checked, and no code may make porting to it impossible. Code specific to one system lives in its own module, behind a trait; business code names no system.

## Why

Two checked systems are what the team can keep working. A third one stays cheap only if its seams are kept.

## Safeguards

- The CI checks Windows and Linux; a gap on Linux is written where the code is.
- Each per-system module stays, even the one CI does not compile.
- What one system does not guarantee is said, never assumed.
