# Release notes

The notes of each release, newest first: the updater shows them in the app, and the Release on GitHub carries them, so they are written in plain English, for the people who use Jarvis. A section says what changes for them, without ticket or pull request numbers. Its heading is the version exactly, without the `v` of the tag (`## 0.2.0`, `## 0.2.0-beta.1`). A tag whose version has no section here, or an empty one, stops the release (`.github/scripts/release-notes.mjs`).

## 0.1.0-beta.6

- Mail and Calendar are removed. They will come back as connections to the services you use, such as Gmail, Outlook and Google Calendar. Jarvis starts as before if you had turned them on.
- Mail templates: keep the emails you write again and again, with the words that change in braces, such as {prénom}. Jarvis fills one in, asks you for what is missing, and sends it through your Gmail or Outlook connection once you approve it. Turn it on in "Fonctions".

## 0.1.0-beta.5

- Every plugin is installed: Mail, Calendar, Study, Office, Writing and Screen join Files, Reminders and Web search. They start turned off, except Reminders and Web search: turn them on in "Fonctions".
- Mail: Jarvis reads your inbox, sums up a thread, files your emails by your rules and can undo a filing. It writes from your templates and shows you each email for approval before sending it.
- Calendar: your schedule, free slots and an announcement before each event, on your computer or on a CalDAV calendar. Each invitation is shown to you before it goes out.
- Plugin accounts are set in each plugin's settings, and passwords go into the Windows credential vault.
- The model fits entirely on an 8 GB graphics card: answers come faster and the voice keeps up with the text.
- Saying "Jarvis" or "stop" while Jarvis speaks cuts it off at once.
- After "Jarvis" said on its own, Jarvis hears your request instead of listening without answering.
- Ask which plugins are installed and Jarvis lists them. It speaks to you informally and does not read tool names aloud.
- The text that follows an action starts on a new line, and a long answer opens full screen.
- An update ready to install shows on the settings icon and in the notification area menu.
- The answer shows neither greyed out nor shifted.
- The reminders folder causes no error at start.
- In full screen, each function with something to show has its button on the side. It opens its window, Reminders first: the list, add, mark as done, postpone.
- The orb stays on its own, with no text beside it, and Alt+F4 does not make it disappear.
- The installer carries the Jarvis logo.

## 0.1.0-beta.4

- "Fonctions" in the settings lists the installed plugins, their tools, and for each tool: always, ask or never.
- Jarvis wakes up when it hears its name in what you say.
- After an answer, Jarvis keeps listening for 20 seconds, then waits for its name. After 5 minutes without an exchange, the conversation closes and the next one starts afresh.
- "Pause" or "stop listening to me" pauses Jarvis: it waits for its name or the shortcut, and resumes the same conversation.
- While the model loads, Jarvis takes no request.
- Right-clicking shows no browser menu, and the interface text cannot be selected.
- The "Confidentialité" section keeps only the settings that do something.
- The texts of the welcome screen, the settings and the windows are shorter.
- The core's animations are back.
