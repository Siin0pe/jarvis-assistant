# ADR-0174: The name is heard only in its spellings, and the sound lists are removed

- Status: Proposed; the call rule of point 4 superseded by [ADR-0197](ADR-0197-the-name-heard-is-enough.md)
- Date: 2026-12-28
- Ticket: JAR-734
- Supersedes: the sound lists of point 3 of [ADR-0094](ADR-0094-name-boosted-and-heard.md)
- Amends: point 2 of [ADR-0172](ADR-0172-call-rule-by-punctuation.md)

## Context

`Addressing` read as the name three hand-written lists of sounds beside the
spellings of `jarvis_protocol::spoken_name::is_spoken_name`: `HEARD_ONSETS`
and `HEARD_ALONE_ONSETS` for a name heard with another first sound
(« Travis », « Charvis », « Parvis »), and `GLUED` for a short word glued
before it (« Heyjarvis », « Okjarvis »). Each new misreading of the name
needed an entry in a list, and a real first name said in the room could wake
Jarvis.

The name boost already favours the model's own spelling ([ADR-0094](ADR-0094-name-boosted-and-heard.md),
points 1 and 2): Nemotron searches a beam of 4 hypotheses with « Jarvis »
written in its own pieces as hotwords. The second pass of the medium and
heavy recognition models has no boost; it falls back to the stream's
request.

## Decision

1. **The name is a spelling of `is_spoken_name` alone.** `half_heard`,
   `sounds_like_name` and the lists `HEARD_ONSETS`, `HEARD_ALONE_ONSETS`
   and `GLUED` are removed. A word heard with another first sound
   (« Travis, quelle heure est-il ? ») or a short word glued before the
   name (« Heyjarvis, what time is it? ») is no longer the name.
2. **« J'arvis » stays.** A `j'` read with the rest of the name is the
   spelling of the name ([ADR-0080](ADR-0080-wake-by-transcript.md)), not a
   list of sounds.
3. **The score stays 1.5 until the measure.** `NAME_BOOST_SCORE` keeps its
   value ([ADR-0094](ADR-0094-name-boosted-and-heard.md)). The measure
   compares the wakes on calls and the false wakes with JAR-733, on the
   user's recordings (counts only) and on the synthetic corpus of
   [wake-by-transcript.md](../research/wake-by-transcript.md). If 1.5 gives
   fewer wakes or more false wakes, the score is tried at 2 then 3 and the
   first that holds is kept, word error rate and real time compared; without
   one, the counts stay in `wake-by-transcript.md`. The measure remains to
   make and does not hold the merge.
4. **The rest of point 3 of ADR-0094 stands**: the ending `ez`, the spelling
   « Janvis », and a copy of the name's short take (`ShortWord::Name`) read
   as a call by the call rule.
5. **No stored data changes.**

## Consequences

- Not measured: the wake rate and false wakes without the sound lists on
  the recordings and the synthetic corpus; the measure stays open in
  [wake-by-transcript.md](../research/wake-by-transcript.md).
- A call that Nemotron writes with another first sound or with an
  interjection glued to the name (« Travis, quelle heure est-il ? »,
  « Heyjarvis, what time is it? ») no longer wakes Jarvis: the name boost
  must make the recognizer write « Jarvis ».
- The call rule keeps no list of first sounds or glued words: a name
  misread that way is answered by the name boost, never by a new list.
- `sounds_like_name` leaves the public API of `jarvis-protocol`.

## Sources

- JAR-734 and its design note.
- [ADR-0080](ADR-0080-wake-by-transcript.md), [ADR-0094](ADR-0094-name-boosted-and-heard.md), [ADR-0172](ADR-0172-call-rule-by-punctuation.md).
- `crates/jarvis-protocol/src/spoken_name.rs`, `crates/jarvis-voice/src/wake/address.rs`, `crates/jarvis-voice/src/wake/address/lexicon.rs`.
- `crates/jarvis-voice/src/stt/transducer/name_boost.rs` (the hotwords).
