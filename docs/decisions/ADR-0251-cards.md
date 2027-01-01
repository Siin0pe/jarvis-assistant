# ADR-0251: Cards and spoken answers

## Decision

One card groups the steps of a plan to validate, and says who an action goes to. It is answered by its buttons, or aloud by the exact « oui », « yes », « non » or « no ». Any other sentence is a request: the card closes with nothing run.

## Why

A confirmation is only worth what the user saw or heard of it. A longer list of ways to say yes is a longer list of ways to accept by mistake.

## Safeguards

- The card shows everything that will run, from the real arguments, never from the model.
- A spoken yes counts only if the whole announcement was said, and never if it may be Jarvis's own echo.
- After outside text, what leaves the computer is answered on screen.
- A sending action that names nobody is refused; its addresses are checked.
- Keeping a procedure takes its yes on screen.
- A typed text answers no card.
- A cancelled or closed card runs nothing.
