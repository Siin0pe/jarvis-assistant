# ADR-0243: Models

## Decision

models.lock is the only list, one version per model. Jarvis downloads in the background, with resume, the chosen model and no other. Models live in the data folder or a chosen folder; a move copies, checks, then switches. A new model counts only once ready, else the old one comes back and Jarvis says so.

## Why

One list keeps what is shipped, checked and offered the same thing. Models weigh gigabytes: downloading the wrong one or losing the working one is costly.

## Safeguards

- Size and SHA-256 are checked before a file is used.
- A model identifier cannot lead out of the models folder.
- A chosen folder is guarded like the data folder, even when its disk is absent.
- A missing disk starts without creating or downloading anything.
- Uninstalling removes only Jarvis's own folder, never its neighbours.
- Free space is checked before a download.
