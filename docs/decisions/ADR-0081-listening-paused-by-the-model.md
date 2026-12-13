# ADR-0081: The model pauses listening when asked in any words

- Status: Superseded by [ADR-0083](ADR-0083-rest-and-pause-on-request.md)
- Date: 2026-12-12
- Ticket: JAR-297

## Context

On the beta, a user asked Jarvis several times, in their own words, to stop answering (« Je t'ai dit d'arrêter, c'est-à-dire même si après je dis quelque chose, tu t'arrêtes »). Jarvis answered every sentence, then said it could not stop. Three causes:

- A direct command is recognized only when it is said alone (JAR-113).
- The model had no tool that acts on listening.
- After each answer, the 20 s follow-up window turned whatever was said next into a request.

## Decision

1. **A core tool, `listen.pause`**, with no argument, always offered. It does what the direct command « pause » does (EF-26): listening stops, and the conversation is kept. The turn's relay pauses listening when it sees the call, through `ListenController::pause`, the direct command's path. It never cuts the turn: the answer (« d'accord, je me tais ») is still said. Its end opens no follow-up window, since `answered` acts only on active listening. « Jarvis » takes the same conversation up again.
2. **No `listen.stop` for the model.** Closing the conversation (EF-27) on a sentence that may have been misheard loses its context for good, whereas a pause is undone by « Jarvis ». Closing the session also interrupts the running turn, which would be the very turn saying goodbye. « au revoir » said alone stays the direct command that closes it.
3. **No card and no announcement** (`read_only`), even after text from outside (ADR-0030). The tool only takes a capability away, as the direct command does with no card. It is not among the steps asked once (`untrusted.rs`).
4. **The system prompt** tells the model to call it when the user asks, in any words, to be quiet, to stop answering or to stop listening, then to say a short goodbye. The core does exactly that.
5. **The direct command « pause »** also takes the beta's requests said alone: « arrête de me répondre », « arrête de répondre », « ne me réponds plus », « ne réponds plus », « stop answering », « stop answering me », « stop responding ». The same words followed by an object (« ne réponds plus à ses mails ») still go to the model, and tests check it.

## The follow-up window: to decide

What other assistants do (read 2026-12-12):

- **Alexa's Follow-Up Mode** listens about 5 s after an answer. « stop », « cancel » and « thank you » end it ([AFTVnews](https://www.aftvnews.com/?p=28016), [TechRadar](https://techradar.com/how-to/what-is-amazon-follow-up-mode-and-how-it-makes-conversing-with-alexa-easier), [Digital Trends](https://www.digitaltrends.com/home/amazon-alexa-follow-up/)).
- **Google Assistant's Continued Conversation** listens about 8 s, and Gemini for Home up to about 15 s ([Google Nest Help](https://support.google.com/googlenest/answer/7685981?hl=en), [9to5Google](https://9to5google.com/2026/04/21/gemini-home-continued-conversation/)).
- **Home Assistant Assist** listens again only when the conversation agent sets its « continue » flag, in practice when the answer is a question ([community thread](https://community.home-assistant.io/t/what-is-continued-conversation-for-voice-assistant-pe/864058)). Users who reopened the microphone after every answer report a loop of answers to a television ([community thread](https://community.home-assistant.io/t/continue-conversation-automatically-on-home-assistant-voice-pe/829487)).

Jarvis's 20 s (`followUpMs`, decided 2026-12-05) is longer than all of them. Proposed, not applied: keep 20 s, or open the window only after an answer that asks something (Home Assistant's rule), or shorten it toward Google's 8 s.

## Consequences

- One more core tool in every request: its spec is about 60 tokens, within the 2 000-token budget of the system prompt and tools (§6.2).
- A model that calls `listen.pause` without being asked pauses listening. Saying « Jarvis » undoes it, and the call shows in the HUD like any other step.
