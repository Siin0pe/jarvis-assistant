# Release notes

The notes of each release, newest first: the updater shows them in the app, and the Release on GitHub carries them, so they are written in plain English, for the people who use Jarvis. A section says what changes for them, without ticket or pull request numbers. Its heading is the version exactly, without the `v` of the tag (`## 0.2.0`, `## 0.2.0-beta.1`). A tag whose version has no section here, or an empty one, stops the release (`.github/scripts/release-notes.mjs`).

## 1.0.0-beta.3

- Google is now a function of its own, off at first. If you had linked Google, turn on "Google" in "Functions" and link your accounts again.
- A new "Weather" function shows the weather of your chosen city under the clock. Turn it on and enter the city. Under "Display", choose which lines appear there.
- The full screen, the orb, the settings and the history have a new look. The request line and its one button stay at the bottom, cards and messages no longer cover the core, a long answer can be read in full in a window of its own, and Jarvis says when you are offline. The list of last exchanges has gone from the full screen: read them in the history.
- "Files" can now read PDF, Word, PowerPoint, spreadsheets, CSV, ODT, EPUB, RTF and .doc files without the Office function. It can also change one passage of a text file, and a replaced file's previous version goes to the recycle bin.
- A new setting, off at first, lets Jarvis put a folder that is not empty in the recycle bin, after you accept the card.
- Add an MCP server installed on your computer under "Add a connection", including Playwright and Git. It asks you before every step.
- Tell Jarvis how you do a task and it can remember the steps.
- Your requests are no longer kept as memories when a conversation ends. Jarvis now brings only your preferences and task steps into a request on its own.
- Jarvis downloads a small new model (about 120 MB) and runs it on your processor, to have the tools close to your request ready from the start.
- Study can complete a revision sheet you already have.
- Jarvis counts days and gives the weekday of a date, knows where your home, Desktop, Documents and Downloads folders are, and searches the web for where a quote or lyrics come from.
- Jarvis wakes again whenever it hears its name, and takes the whole sentence as your request.
- Jarvis now ends a sentence on silence alone. A hesitation may cut your request, and what you say just after is a separate request.
- By voice, a card is answered only by "yes" or "no" alone. Anything else you say closes it and is read as a new request. Saying no to one lets Jarvis finish the rest of your request.
- Without a working model, only "stop", "yes" and "no" still act by voice. Closing the window or turning the voice off are now requests that need the model. Saying "new conversation", "thank you" or "goodbye" no longer starts or ends a conversation.
- The model now decides more, with fewer fixed rules, so check what matters: Jarvis no longer corrects itself when it wrongly says a mail was sent or an action done, may answer a repeated question from memory, may misread a number written like 2,500, and may not open a file you attached. It may also set a reminder or a timer for another time than the one you asked for, or say a wrong date: check the date shown under its answer.
- Write the names of applications and music players in full, and paths as they are on disk.
- A function that stops working is now reported on screen only, not aloud.
- Searching your notes only finds the words as they are written in a note.
- On speakers, bits of what Jarvis says may end up in your request.
- Web search makes one attempt, without falling back on Wikipedia, and Jarvis opens the pages it finds less often.
- Connected services from outside the catalogue now ask you before every step, reading included. Excel formulas are asked for each time.
- A change to a file that your system runs at startup now asks you every time.
- Reminders count "tomorrow" or "in three days" from your computer's clock.
- A sentence said while Jarvis is still working is no longer lost, and a pause silences it at once. It no longer says "I'm on it" or other set phrases while it works.
- If the model stays silent for two minutes, the request now ends and the model restarts.
- Fixes a crash when reading two screens in a row on Windows.

## 1.0.0-beta.2

- Jarvis now speaks English as well as French: choose the language on first launch or in "Settings", "General". The screens, cards, notices, tray menu and functions follow it at once, and a new installation starts in your system's language.
- Attach up to 10 files, 4 of them images, to a typed request with "+", or paste text or an image. Jarvis reads them before answering when the matching function is on in "Functions": "Files" for images and text, "Office documents" for Word, Excel and PowerPoint, "Study" for PDF. Images need a model that can see them.
- A long file is now read whole, in parts, with its answer built from what Jarvis kept of each part; this takes a while. Past 256 KiB read in one request, Jarvis says it reads only the beginning.
- Jarvis refuses to rewrite a long file if that would drop more than half of it.
- A function that is on but lacks a required setting, such as Mail without an account, now shows that it needs configuring and is not used until you fill it in. It no longer takes the place of a connected Gmail.
- With Gmail connected, Jarvis knows your address, so it can send a mail to yourself, and opens one of the mails it just listed when you say which. It also no longer pauses itself after sending one.
- The full screen shows your words while you are still speaking.
- A new "Music" function says what is playing and plays, pauses or skips in the player already open. It cannot search for a song or an artist.
- After an action that changes something, a short line under the answer says what was done, refused or failed, and it stays in the history.
- Ask to connect a service and Jarvis looks for its server, shows it on a card with a warning if it is not official, then goes on with your request.
- Connected services ask you every time before a step that cannot be undone, even if you chose "Always". A server you added from outside the catalogue now asks for every tool that does more than read, draft or label, and sometimes for those too. Their cards show everything that will be sent, and removing a connection forgets its permissions. Google Calendar, Gmail and Drive now offer a fixed list of tools.
- Answer a card with "yes" or "no" even while Jarvis is still asking.
- A hesitation no longer cuts your request: Jarvis waits longer, and joins what you say just after to what it already heard.
- Jarvis now wakes only to its name set apart as a call. "Travis", "Merci Jarvis", or a name run into the question without a pause may no longer wake it.
- A misheard "minuteur" is no longer corrected, so you may need to say it again.
- Jarvis no longer forces a look-up for prices, rates, weather or sums, and may answer from memory: ask it to search when the figure matters. It may also open an answer with a needless sentence.
- A microphone with noise suppression is now recognised by its name only (NVIDIA Broadcast, RTX Voice, Krisp, Voicemod).
- The voice reads "m²" and "km³", short dates and abbreviations correctly.
- Mail: a new "Sending encryption" setting chooses TLS or STARTTLS, so a server that asks for STARTTLS on another port than 587, such as 25 or 2525, can now send. Mail is never sent unencrypted. A port you had already entered is kept: if the SMTP port field shows 465 and you choose STARTTLS, empty it.
- Mail: enter your IMAP and SMTP servers in "Functions". When the IMAP server is missing, Jarvis shows the servers Thunderbird's database finds for your address's domain; they are used only once you enter them. If you had set only your address and password, add the servers after the update. Some providers ask for an app password.
- Mail: a conversation now lists attachment names and sizes, and Jarvis says when it cannot find your sent mail.
- Reminders keep running after a saving error, and Jarvis tells you about it.
- Study: an existing correction is never replaced. Code in revision sheets and exercises is now shown in one colour.
- Web search follows the language of your request, and "la musique" or "la vidéo" open your usual folders.
- Models: a full disk is reported as such, "Cancel" responds during file checks, and moving the models folder is safer.
- A failed update check is no longer shown as "up to date".
- A new connection appears without reopening "Functions", the small orb now says when updates stop coming through, and the keyboard keeps its place in more places.
- Windows: a function that crashes is now noticed even if a program it started is still running.
- Linux: fixes a flaw that let another local program cut Jarvis off from the session bus.
- What you write or say is kept out of the logs in more error cases.

## 1.0.0-beta.1

- Mail: a new function reads and sends the mail of Free, Orange, Wanadoo and other providers that take a password. Turn it on in "Fonctions" and enter your address and password (Gmail and Orange want an app password). Every mail is shown whole and waits for your approval.
- AMD graphics cards can now run the model, instead of the processor. A new setting, "Carte graphique", chooses between automatic, CUDA, Vulkan and processor.
- A minimal view of the full screen keeps only the orb and the subtitles: use the corner button, Ctrl+E, "Affichage", or ask for it.
- At rest, the full screen suggests up to three requests under the last answer.
- A new, calmer look: fewer text sizes, one frame shape and solid panels.
- Ask in words to go full screen, windowed, borderless, larger or back to the orb, and Jarvis changes its own window.
- Saying "stop" while Jarvis speaks silences it at once, and a new request no longer waits for the previous one to finish.
- Calls such as "Jarvis s'il te plaît" or "Jarvis à midi" are now heard.
- The voice reads "1 000 €", "21.5 °C", dotted numbers, phone numbers and names like "Monsieur X" correctly, and no longer glues a tool's name to the next word.
- Reminders: lengths such as "une dizaine de minutes" or "1,5 heure" are understood or nothing is created, you can extend a running timer, and Jarvis reads back exactly what was saved, with the day before the date.
- "Après-demain" is no longer taken for "demain".
- Jarvis answers faster in a long conversation, runs several look-ups at once, and stops when it keeps repeating the same step.
- Saying "non" to a card ends the request there, with no other attempt.
- A card is no longer approved by a key held down, nor by a spoken "oui" when part of it was not read aloud. It stays usable over an open popup.
- Asking to open an application that is already open behind another window no longer starts a second one.
- Permissions now apply to a whole tool. Turning a function off no longer asks for confirmation, and Jarvis says which other functions stopped with it.
- A model file of your own that is larger than your graphics card is accepted with a warning instead of refused. Bringing a new file while yours is in use now loads it.
- Moving the models folder can no longer delete it when the same folder is reached through another path, such as a network share.
- Web search ignores the system proxy, so that it cannot reach addresses on your own network, and reads figures from public sources more reliably.
- Files and Office: a rename that only changes capitals works, Word text boxes are read once, and replacing text in Word handles "^" as written.
- The light theme applies to the small orb window too, the keyboard keeps its place after you change a setting, and arrows work in the history search field.
- When the model server fails or the conversation is too long, Jarvis says why.
- Asked about its own instructions, Jarvis is no longer stopped beforehand: it is still told not to quote them, but may sum them up.

## 0.1.0-beta.12

- Connections: Google Drive, Docs and Sheets join Google Agenda and Gmail. Jarvis finds a file, reads it, and changes a document or a table after a card that names it. Google Slides is listed too, but does not work yet.
- Adding a connection takes one field: search a service by its name or paste an address. Its rights are shown first, a failure is explained, and an example to try is offered once it is ready.
- Ask for your mail or your calendar with no account linked: Jarvis offers to link it, then goes on with your request.
- Notes: a new function keeps your notes, with its own window.
- On Windows, place, minimise or close an open window by voice.
- Calculations are worked out by a real calculator instead of by the model, and "3.500" or "2,500" is read as you mean it.
- Full screen: a large clock, your next reminder, your next Google Agenda event if you always allow its reading, and your latest exchanges on the right.
- A "Parler" button starts listening, even while Jarvis speaks. You can also cut the microphone or Jarvis's voice in one click, or choose to hold a key to talk.
- Jarvis goes quiet first when you interrupt it. The "Arrêter" button now also pauses listening: say "Jarvis" to take up the conversation.
- The voice skips code blocks and goes on with the rest of the answer, and no longer says the technical name of a tool.
- Jarvis no longer narrates each step, nor says it has no access to something it then shows you.
- Reminders: changing the length of a running timer keeps it, a timer starts at once, and Jarvis no longer keeps a day you never said.
- Settings, "Mémoire": correct something Jarvis remembers without deleting it.
- Quiz: your answer is passed to the quiz, which corrects it, instead of being judged by Jarvis alone.
- Settings: choose how much of a conversation the model keeps in mind (32k, 128k or 256k).
- The small window shows your request and the answer, and a card waiting for your approval shows on every screen.
- Every screen can be used with the keyboard alone or with the sound off.
- Linux: volume, applications and battery work by voice.

## 0.1.0-beta.11

- First launch: Jarvis asks where to put its models before downloading anything, shows the space they need, and waits until the disk has enough room.
- Settings, "Général": move the models to another folder or disk. Jarvis checks every copied file, then restarts and removes the old folder. Uninstalling with your data also removes the folder you chose.
- Model picker: one entry per model, without near duplicates. The two larger models are now offered from 24 GB of graphics memory, and every model above 8 GB says it can also run from 8 GB with system memory.
- A second request like the one before, such as another reminder, is carried out instead of only being said done.
- "Réponds-moi toujours en deux phrases" and other lasting requests are really remembered.
- "Annule-le" with several reminders: Jarvis asks which one.
- A folder or an application named by voice is found or offered under its real name, even with hyphens, capitals or accents.
- Asked about what is on your screen, Jarvis looks at it instead of saying it cannot see it.
- History: each message shows its time, and a conversation taken up on another day names each day.
- Jarvis no longer reveals its internal instructions.

## 0.1.0-beta.10

- Google Agenda and Gmail link in one click, with no Google key of your own to create.
- Office: Excel and PowerPoint files are read and changed without Office installed, on Windows and Linux.
- Mail: Jarvis shows the whole message on one card before sending it, and never says a mail was sent when it was not.
- Web search: recent news and facts are searched instead of answered from memory, the page is read when the results do not answer, and live figures (prices, markets, weather) come from public sources.
- The time in another city is worked out from the time zone database instead of guessed.
- Reminders: the date comes with its weekday, a date in the past is refused, and the card of each step names the reminder.
- Jarvis no longer claims it changed, cancelled or saved something when it only looked, and a request asked again reads your things again.
- "Laisse-moi tranquille", or a pause typed in the chat, now really pauses listening.
- After a "non" on a card, Jarvis says it leaves it; the card goes away once answered.
- Jarvis keeps your name apart from its own and remembers your preferences at every turn.
- With many plugins on, a plugin that does not fit is loaded when needed instead of being left out.
- The voice skips links, technical ids and pictograms, and spoken updates are paced so stale ones are dropped.
- Settings: switching models shows the download progress and the real state of the switch, and the processed-microphone warning sits under its row.
- Updating on Windows waits for a program that holds Jarvis's files instead of giving up.

## 0.1.0-beta.9

- Models: Muse Glimmer 1.5 (30B) joins the catalogue beside Qwen4-35B-A3B. Screen reading runs on the graphics card, and larger models automatically offload part of their weights to system memory when the graphics card alone is too small.
- Model picker: each choice now shows the model's name and the memory it needs instead of generic size labels.
- Voices: four voices per language in French and English (two women and two men) instead of one, with pre-recorded samples to listen to before downloading. Extra voices reuse the shared model files instead of downloading them again, and asking Jarvis to change its voice now switches between installed voices.
- Files: asking for "ma clé USB" finds the removable drive plugged into your computer without naming its drive letter.
- Reminders: when you give no time, or no day for a monthly or yearly one, Jarvis asks for it instead of making one up.
- Reminders: after a change, Jarvis knows what the reminder was and what it is now, so it can tell you both. Deleting one asks first, and Jarvis only changes a reminder it has just looked up.
- Jarvis no longer says it did something when it did nothing: it tries again before answering, and says so if it is still not done.
- Turn on a function from the card Jarvis shows, and it goes on with your request without you repeating it.
- Answers on screen name tools in plain words, as the voice already did.
- When Jarvis starts with your computer, it opens as the small orb at the bottom right.
- The function bar only shows the functions that have a window.
- First launch: Jarvis recommends the speech recognition model that suits your processor.
- Updating or uninstalling on Windows waits for Jarvis to finish closing before replacing its files.

## 0.1.0-beta.8

- Listening: your answer right after Jarvis speaks is heard instead of being dropped as a voice from elsewhere, a sentence started as the window closes is no longer lost, and cutting Jarvis off while you keep talking no longer leaves it deaf.
- A sound-alike of "Jarvis" said on its own (starting with ch, sh, tch or p) wakes it.
- Say "oui" or "non" aloud to answer a card. Jarvis reads the action first; a step that sends something out of your computer still needs a click.
- Replacing the selected text works again: the focus goes back to your window before the text is pasted.
- Jarvis names tools in plain words, not by their code names.
- Screen: Jarvis can look at any of your screens or all of them at once, says "je regarde ton écran" as it starts, and reads a screen in about 8 seconds instead of a minute. A new setting, "Lecture de l'écran", chooses between fast and precise reading.
- A connection with many tools no longer makes every answer fail: Jarvis loads a tool's details only when it needs them.
- Ask Jarvis to connect an online MCP server: it shows a card with what the connection can read and do, and only your click adds it.
- "Fonctions" takes the style of the other settings pages. Each tool says whether it only reads or changes your data, and its saved rules sit under it.
- The "Autorisations" page is gone: rules live under their tool in "Fonctions", folders in "Confidentialité".
- New windows: Mail templates (see, add, change and remove your templates), Révisions (your decks of revision cards) and Files (the last changes Jarvis made, and a button to the folder settings).
- The function bar shows every function you turn on, at once.
- First launch: the machine step shows your processor and memory, the microphone step fits in one column, a real download bar follows every model at each step, and a processed microphone is flagged with the direct one offered.
- Updating or uninstalling removes the programs of retired plugins.

## 0.1.0-beta.7

- Connections: add one from "Fonctions", with a "Connexion" label beside the plugins. Pick Google Calendar or Gmail from the catalogue, or paste the address of an online MCP server: Jarvis reads it first and shows its name, its publisher and what it can read and change before you sign in.
- Each tool of a connection is set like the others: always, ask or never. Every tool of a connection asks by default.
- The first launch puts the model recommended for your computer first, with what it brings in one line; the others are folded below.
- The heavy recognition model installs again.
- Jarvis hears its name said alone better, even when it comes out a little off.
- A sound alone ("euh", "hmm") or a noise of the room is never taken for a request.

## 0.1.0-beta.6

- Mail and Calendar are removed. They will come back as connections to the services you use, such as Gmail, Outlook and Google Calendar. Jarvis starts as before if you had turned them on.
- Connections: Jarvis knows how to connect to online services that speak MCP, with the sign-in in your browser and the keys in the Windows credential vault. The screen to add one comes in the next beta.
- Mail templates: keep the e-mails you write again and again, with the words that change in braces, such as {prénom}. Jarvis fills one in, asks you for what is missing, and, once connections can be added, sends it through your Gmail or Outlook connection after you approve it. Turn it on in "Fonctions".
- Permissions are set tool by tool in "Fonctions": always, ask or never, for every tool. The global validation mode is gone. Jarvis never changes a permission itself.
- When a function you need is turned off, Jarvis names it and offers to turn it on, instead of saying it cannot. You confirm on a card.
- A plugin can need another one: turning it on turns on the other too.
- Study makes real revision sheets and exercises, laid out by the plugin, as PDF by default (Word, HTML or Markdown on request). The quiz asks one short question at a time and answers in one sentence.
- Files and the new System function know your usual folders (Documents, Desktop, Downloads…) and find the closest path when a name is a little off.
- Recognition: choose a light, medium or heavy model in the settings. Medium and heavy transcribe each request a second time for fewer mistakes. The chosen model downloads when you pick it and applies without a restart.
- Recognition follows the language set in the settings.
- Jarvis hears its name better, even when it comes out as "Travis".
- Every usual way to say stop ("stop", "arrête-toi", "tais-toi", "chut", "ça suffit"…) stops Jarvis at once, without an answer. A stop ends only the answer it is said over: the next request goes through.
- Ask Jarvis in your own words to pause or to be quiet and it does. "Tu es là ?" gets an answer straight away.
- During a conversation, Jarvis keeps only what answers it: a video talking in the background no longer sends requests.
- When Jarvis opens a settings page, it knows what the page holds and can go on with the rest of your request.
- Jarvis chains several actions without talking between them.
- The answer shows at the pace of the voice that reads it.
- The voice reads numbers, dates, units and Roman numerals in words.
- Only the voices you can use are shown, and "Écouter un essai" plays a sample of each voice before you download it.
- Web search spaces its requests, tries again, and falls back on Wikipedia when the search engine refuses.
- Function windows draw on Jarvis's background, in its style, and update by themselves. The Reminders window adds, moves and marks reminders done, and says what failed.
- The function bar sits on the side you choose, and its windows can be moved.
- In "Activité", several calls of the same tool in a row share one box, with how long each took.
- The first launch: the app's logo and name head the steps, the machine step shows your graphics card, its memory and its driver, the model step says which file you can bring yourself and refuses a split or too large one, and Jarvis stays asleep until the end.
- Closing the settings takes you back to where you opened them.
- The setting to start with Windows says where Jarvis's icon sits near the clock.
- The texts of the welcome screen, the settings and the windows are shorter.
- Uninstalling stops every Jarvis process and can delete your data when you tick the box.

## 0.1.0-beta.5

- Every plugin is installed: Mail, Calendar, Study, Office, Writing and Screen join Files, Reminders and Web search. They start turned off, except Reminders and Web search: turn them on in "Fonctions".
- Mail: Jarvis reads your inbox, sums up a thread, files your e-mails by your rules and can undo a filing. It writes from your templates and shows you each e-mail for approval before sending it.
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
