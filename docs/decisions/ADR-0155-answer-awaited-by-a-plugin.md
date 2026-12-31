# ADR-0155: A plugin declares the answer it waits for

- Status: Proposed; « merci » in point 6 superseded by [ADR-0219](ADR-0219-only-stop-yes-and-no-act-without-the-model.md); « A claimed action is cut » in point 5 superseded by [ADR-0223](ADR-0223-an-answer-is-never-judged-by-its-words.md)
- Date: 2026-12-25
- Ticket: JAR-478
- Completes: [ADR-0015](ADR-0015-agent-loop-ports-and-guards.md) (the loop's guards)

## Context

During an oral quiz, the model knows the answer and judges it itself instead of calling `study.quiz_answer`: 1 to 2 calls out of 6 on the tools bench (Qwen3.5-9B). The quiz then counts nothing and never asks the next question. The core holds no business features (spec §5, principle 1): it cannot know a quiz, nor its tools' names.

## Decision

1. A successful tool result may declare `awaits`: a tool of the same plugin, the arguments already known and the question. MCP servers send it in the result's `_meta["jarvis/awaits"]`. `jarvis.study` declares it while a question of a quiz remains.
2. The declaration is a plugin's words. Its arguments are a JSON object of 1,000 bytes at most, its question one line of 300 characters at most (longer, the question is not said again). It is ignored from a connection, for a tool of another plugin, or for a tool not offered to the turn. It grants nothing: the gate judges the call as any other.
3. The wait is read from the history: the last exchange's declaration, or the one before when the last answer is the reminder, once. Jarvis's notices, and a turn stopped or failed before it said or did anything (loading a tool or a skill does nothing), are no exchange. An exchange whose request said « stop » or « arrête » gives no wait, nor does any before it.
4. While it holds, an answer that does not call the tool is not said. It is asked again once, with a line naming the tool and the arguments, never the question, and saying to call nothing when the message is no answer. The line is read by that step alone.
5. Still without the call, the text goes out, followed by « Ce n'est pas pris en compte. La question reste : … », never twice in a row. A claimed action is cut.
6. The user is never held: the awaited call once proposed to the gate (run, failed or refused) ends the wait, as does another tool that ran (the core's own read of an attached file included, ADR-0126), a request that says « stop » or « arrête », a « stop », « merci » or pause (said, typed or from the screen), a plugin off, and the conversation's end.

## Consequences

- A change of subject is never counted as a wrong answer; during a quiz, it costs a second request to the model and the reminder.
- Another plugin that waits for an answer declares the field; the core changes nothing.
- A turn that holds `awaits` is not read by an older Jarvis (`deny_unknown_fields`); older history reads as before. The protocol version rises.
- Not covered: a verdict after another tool ran, and a `correct` the model judges wrong.
- Not measured: how often the model then calls the tool, and whether it follows the second try's way out. The ticket's 5 out of 6 stays open.

## Sources

- MCP `_meta`: <https://modelcontextprotocol.io/specification/2025-06-18/basic#meta>
