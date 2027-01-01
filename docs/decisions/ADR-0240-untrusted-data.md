# ADR-0240: Untrusted data and protected folders

## Decision

Text from a file, the web, an account or a window is marked as outside text for the turn, and the card names its source: a text cannot hide that warning. A path is resolved, then judged, and the tool receives the judged path. A parent folder is judged as the protected folder it holds. Jarvis's own folders (data, installation, models) are refused to every tool, without asking, as are the folders you forbid. A tool that gives names only may list or search from above these folders.

## Why

A trapped document must not act or rewrite Jarvis.

## Safeguards

- Model, page, file and plugin inputs are parsed into strict types.
- After outside text, keeping a memory or changing a setting asks a card.
- Attaching a file gives no right.
- Among the file tools, only writing overwrites a file; every path a tool takes is declared and judged.
- An address nobody gave is refused; one read in a context note is nobody's.
- Protected folders are judged on the real path, links followed, case ignored.
- A formula can reach the network: asked each time, refused as a plain value.
- After outside text, a closed card's calls are not given back.
- Relative paths with « .. » or links are refused; archive parts are bounded, XML entities never read.
- Changing what runs by itself at startup is always asked.
