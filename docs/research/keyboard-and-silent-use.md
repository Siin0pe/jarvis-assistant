# Keyboard alone and sound off (JAR-575)

Checked on 2026-12-24, Linux (Debian 12), Playwright 1.64.0's Chromium, on the demo pages: the keyboard walk on `origin/main` 29408e52, the reading with the sound off on ad67ab24. It is not the shipped window: what Chromium cannot show is marked **to try by hand**, never passed.

## Method

**Keyboard**: `npm run keyboard -w jarvis-shell` (`bench/keyboard.mjs`, its screens and flows in `bench/keyboard.list.mjs`; `--only a,b` plays those alone). Each screen is opened at a fixed instant of its demo and walked with real `Tab` then `Shift+Tab` presses: every visible, enabled control is reached, the focused one is inside the window and not covered, focusing it changes what is drawn (any change: a ring is judged by eye), no press leaves it where it is (date and time fields, crossed a segment at a time, aside), and nothing clickable has no control. Flows then press keys and read the command the demo sent, what opened or closed and where the focus is. It is not in CI and gates nothing: a finding is checked by hand in Chromium before it is a defect.

**Sound off**: read in the code. Jarvis makes sound by speaking only: no earcon, no system sound. Each thing it says or could say is a line below, with what shows.

## Essential path

Type a request, send it, read the answer, stop it, answer a confirmation card: possible with the keyboard alone and the sound off, in the full screen. One defect on the reading step: the focused answer and request boxes draw no focus ring (JAR-622, fixed since).

## Keyboard, by screen

| Screen (demo) | Keyboard | Ticket |
|---|---|---|
| First launch (`journey`, its 8 steps and their other states; `onboarding`; `autostart_question`) | passed; « Suivant » keeps the focus | |
| Full screen at rest (`fullscreen`, `rest`): type and send, open and close the field, help | passed | |
| Full screen: read the answer, open it large, close it | passed, but no focus ring on the answer box, fixed since | JAR-622 |
| Full screen: long request | no focus ring on the request box, fixed since | JAR-622 |
| Full screen: answer under way, no word said yet | a click opened the answer box, no key did; fixed since | JAR-627 |
| Full screen: « Arrêter », a failed turn, panels, header, notices (`typed_stop`, `failed_turn`, `activity_turn`, `edges`, `notices_fullscreen`) | passed; the answer box of `typed_stop`, shown since and replayed on 2026-12-25, as in « read the answer » above | JAR-622 |
| Small bubble (`reduced_notices`): the orb, its menu with Shift+F10, Escape back to the orb | passed | |
| Small bubble (`reduced_answer`): the reply box and « Fermer » | added to `bench/keyboard.list.mjs`, **to try by hand** | JAR-623 |
| Between the windows (`nav`): settings, history, the orb and back | passed; Escape out of the settings or the history puts the focus on the full screen's heading, not on the button that opened it, as every screen change does (`nav/focus.ts`) | |
| Confirmation card (`card_orb`, `card_orb_untrusted`, `card_orb_delete`, `card_fullscreen`): « Lancer », « Non », Escape | passed | |
| Settings (every section, the rules, the memory correction, the « Ajouter une connexion » window) | passed | |
| Settings · « Lancer au démarrage » (`autostart_setting`, walked on 2026-12-25) | passed | |
| History (`history`, `history_empty`, `history_unavailable`, `history_resume`, `history_delete`) | passed | |
| Functions' windows (reminders, files, mail templates, notes, revision cards; bar left, top, right) | passed; « Fermer » keeps the focus in the page | |
| Popups (`popup_web`, `popup_screen`, `popup_file`, `popup_office`) | every control reached and marked; closing **to try by hand** | |

## Sound off, by what Jarvis says

« Voice off » is the setting « Réponses à voix haute »; « PC muted » leaves it on. The small bubble shows the orb, the card and the notices.

| What is said | Full screen, voice off | Full screen, PC muted | Small bubble | Ticket |
|---|---|---|---|---|
| The model's answer | shown as it arrives | shown at the voice's pace | shown in the reply box (`reduced/Reply.svelte`) as it arrives, with the request and « Fermer » | JAR-623 |
| The wait sentence (« Je m'en occupe. », a slow tool) | notice | notice and spoken | notice | |
| The card's question, « Je continue ? » included | card | card and spoken | card | |
| « répète » | the answer again, as a notice | the answer is already on screen, nothing new | voice off: notice; PC muted: reopens the reply box when spoken aloud | JAR-623 |
| Ready-made phrases (pause, goodbye, « je suis là »…), model down, a plugin's notices and reminders | notice (saying them aloud is [planned](../architecture/core.md)) | notice | notice | |
| Voice test (« Tester la voix », « Écouter un essai ») | « Essai lancé : Jarvis dit une phrase avec cette voix. » (added by #600 after this reading, which found nothing shown: JAR-625); the sentence itself is not written | same | not there | |
| « Jarvis » heard (no sound) | ripple, then « Je t'écoute » | same | ripple and the orb's listening state, no text | |

In the settings and the history, the card, the answer and the notices are not mounted until the full screen is back: the card, the answer and the wait sentence are heard and not seen; any other notice, which nothing says aloud, is neither (JAR-624).

## To try by hand, in the application

- Keyboard: reach the small bubble's window from another application, and the full screen from it, without the mouse.
- Keyboard: the global shortcuts (wake, pause, stop) and push to talk.
- Keyboard: Alt+Tab and the task bar after the move to the small bubble and back.
- Keyboard: a popup opened by a function takes the focus, Escape closes it and gives the focus back.
- Keyboard: after the answer to a card, once the card has left, the focus is where it was.
- Keyboard: a function's window, moved with its handle and closed, gives the focus back to its icon.
- Keyboard: the tray icon's menu.
- Sound off: in the small bubble, a spoken request and its answer (JAR-623).
- Sound off: a spoken request with the settings or the history open (JAR-624).
- Sound off: the voice test, fixed since (JAR-625).

Not looked at: screen readers, contrast (held by `contrast.test.mjs`), Windows and macOS.
