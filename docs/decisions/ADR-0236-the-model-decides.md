# ADR-0236: The model decides

## Decision

Every request goes to the model with the tools and the useful facts. The core never guesses an intention, a promise or a correction from words, and never judges an answer by its words. Three closed exceptions: the name "Jarvis", "stop" alone, and the exact yes or no of a card.

The agent loop is ours: twelve tool steps at most, a bounded time, a stop on repeated calls, adjacent reads in parallel, changes one at a time, tools loaded on demand when they take too much room, the closest given at once. A missing or ambiguous choice is listed or asked, never picked.

## Why

Word lists grow with each bug and differ per language. A framework would hide the guards the loop must hold.

## Safeguards

- A call the permission guard has not validated never runs.
- A malformed call is answered with its reason; none of its calls runs, and it counts as a step.
- A long file is read part by part, by requests without tools.
- Writing never erases more than half of a long file.
- What was done is said by the receipt, not by the model.
- Plugin tool descriptions quote no user, order no tool; results state facts, never instructions: a failure gives a short reason and what is missing.
- The system prompt says never to ask the user to say a password.
- The loop can be cancelled everywhere.
