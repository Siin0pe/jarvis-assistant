# ADR-0078: A model download writes on a thread of its own, over one connection, and its time left follows the last seconds

- Status: Proposed
- Date: 2026-12-12
- Ticket: JAR-295
- Completes: [ADR-0047](ADR-0047-models-installed-by-the-application.md) (keeps « one model at a time »)

## Context

The human's first installation (2026-12-10) announced about 51 minutes for 7.5 GB, about 2.4 MB/s. The ticket asks to measure before choosing a remedy among: several models at once, one file in parallel ranges, other hosts for the GitHub Releases models, another order, a smoothed time left.

Measured on the human's machine on 2026-12-12, shared with other builds, files written under `E:\jarvis-targets\jar-295-dl` and deleted afterwards:

| What | Result |
|---|---|
| `curl`, Hugging Face, Qwen3.5-9B Q4 GGUF, 20 s, 1 / 4 / 8 ranges in parallel | 107–109 / 82–97 / 83–94 MB/s |
| `curl`, GitHub Releases, Nemotron archive (475 MB), 1 / 4 / 8 ranges | whole file in under 20 s for each (at least 24 MB/s, the time cut the measure) |
| Time to first byte (connection, TLS, redirect) | 0.10–0.32 s per file |
| `reqwest` 0.13, Hugging Face projector (918 MB), body alone | 70–101 MB/s |
| the same, SHA-256 of each chunk | the hash costs 0.5–0.7 s for 918 MB |
| the same, written through `tokio::fs::File` and a 1 MiB `BufWriter` | 44 MB/s |
| the same, hashed and written so, as `download.rs` did | 27–30 MB/s |
| the same, written with `std::fs` on the async thread | 55 MB/s |
| `jarvis-models fetch qwen3.5-9b-mmproj` (918 MB), before | 35.3 s, 26 MB/s |
| `jarvis-models fetch` Nemotron (475 MB, `tar.bz2`), before | 70 s with its unpacking |

What the measures say:

- **One connection fills this line**: Hugging Face's CDN gave 108 MB/s to one `curl`, and parallel ranges gave less. A plain HTTP client gets the file through Xet's bridge, « a single URL from the bridge which does the work of reconstructing the request file » ([Xet, legacy clients](https://huggingface.co/docs/hub/xet/legacy-git-lfs)); Xet's chunk deduplication speeds up uploads and new versions, not a first download, and `hf_xet` keeps no download cache ([using Xet storage](https://huggingface.co/docs/hub/xet/using-xet-storage)). aria2c itself uses one connection per server by default (`--max-connection-per-server`, default 1, [manual](https://aria2.github.io/manual/en/html/aria2c.html)). GitHub publishes nothing on parallel ranges of release assets.
- **The bottleneck was the code**: the body was read, hashed, then written through `tokio::fs::File` before the next read, so the network waited for the disk and the disk for the network. Tokio warns of it: « Tokio's file uses `spawn_blocking` behind the scenes, and this has serious performance consequences », and advises `std::fs` inside `spawn_blocking` ([`tokio::fs`](https://docs.rs/tokio/latest/tokio/fs/index.html)).
- **The time left was the run's average**: the bytes received since the run started, over its whole time, which counts the short files, each connection, and the unpacking of an archive (tens of seconds with no byte received) before the big model, so early in a run it said far longer than the big model would take.

The 2.4 MB/s of 2026-12-10 is not reproduced here; the slowest step measured here is the disk (see Consequences): this machine's line gives about 100 MB/s. A slower line, a debug build or the run's average early on would each lower what the HUD said; none is measured on that run.

## Decision

1. **The disk side of a download runs on a blocking thread of its own** (`jarvis-models`, `download/writer.rs`). The network side gathers the body in blocks of 1 MiB and hands them through a queue of 8 blocks; the thread hashes each block and writes it with `std::fs`. When the queue is full the network side waits: a download holds at most 10 MiB in memory. A write that fails stops the thread, and the network side stops at its next block with the error. A cancel or a broken connection hands the last block over and waits for the thread, so every byte received is on disk when `fetch` returns, and the next run resumes from it. The partial file's opening, its truncation and `sync_all` run on blocking threads too. Unchanged: the SHA-256 over the whole file before the rename, `sync_all` then rename, the `Range` resume and its checks, a server that ignores the range, 30 s to connect and 60 s without a byte (JAR-82). The number is **proposed**: 8 MiB is 80 ms of the measured 100 MB/s, a disk that stalls under load; to be confirmed by the human.
2. **One connection per file, one model at a time**, as ADR-0047 said: on the measured line, parallel ranges gained nothing, and they would cost a SHA-256 no longer computed as the bytes arrive, one partial state per range, and a resume per range. To be measured again on a line where one connection does not fill it.
3. **The GitHub Releases models stay where they are**: their download took under 20 s; their unpacking, not their host, is the larger part of their time.
4. **The time left follows the last seconds**: each tick's bytes over its duration, averaged with the weight `0.1 ^ (age / 15 s)` and corrected by the sum of the weights, as indicatif's estimator does (`EXPONENTIAL_WEIGHTING_SECONDS = 15`, console-rs/indicatif `src/state.rs`). Only bytes received count (a resume's bytes took no time), ticks before the first byte are no speed, and a tick with no byte after it (an archive unpacking) is a speed of zero, so the time left grows. **Proposed**, to be confirmed by the human. The progress is still sent at most once a second (`PROGRESS_TICK`).

## Consequences

- **No gain was measured on the human's machine.** The same downloads after the change, alternated with the binary before it, on the same line (2026-12-12, disk `E:` shared with four other builds):

  | Download | Before | After |
  |---|---|---|
  | Projector, 918 MB, three runs | 37.5 / 25.5 / 27.0 s | 45.6 / 33.7 / 26.1 s |
  | Qwen3.5-9B Q4, 5.68 GB | 162.1 s (35.0 MB/s) | 161.9 s (35.1 MB/s) |
  | Raw write of 2 GiB with `fsync` on the same disk, at that time | 26 and 17 MB/s | |

  On that disk under that load, the download is bound by the disk, before as after: the measure cannot tell the change's effect. Whether the thread of its own makes the first launch faster is still to be measured on a machine whose disk writes faster than its line (the data folder's own disk, not loaded), before this ADR is accepted.
- `models.state`'s `remainingMs` keeps its meaning and its type; no protocol change.
- A file's progress counts the bytes received, at most the queue's 8 MiB ahead of the disk; all of them are on disk when the download returns.
- Not done, to be measured on another line first: several models at once, ranges in parallel, another host for the GitHub Releases archives, voice and listening before the rest (already the manifest's order for the small models; the language model is added by the journey).

## Sources

- Measures above, JAR-295; scripts not kept (a `curl` loop and a temporary `reqwest` example).
- [`tokio::fs`](https://docs.rs/tokio/latest/tokio/fs/index.html), [Hugging Face Xet storage](https://huggingface.co/docs/hub/xet/using-xet-storage), [Xet for legacy clients](https://huggingface.co/docs/hub/xet/legacy-git-lfs), [Hugging Face rate limits](https://huggingface.co/docs/hub/rate-limits), [aria2c manual](https://aria2.github.io/manual/en/html/aria2c.html), indicatif `src/state.rs` ([console-rs/indicatif](https://github.com/console-rs/indicatif)).
