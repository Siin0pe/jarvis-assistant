# The HUD's texts (ADR-0175): the approval card, the answer, the entry, the popups and the privacy page.
conversation-approval-waiting = I am waiting for your answer
conversation-approval-run = Run
conversation-approval-no = No
conversation-approval-addConnection = Add
conversation-approval-addConnectionAnyway = Add anyway
conversation-approval-link-gmail = Link my mailbox
conversation-approval-link-google_calendar = Link my calendar
conversation-approval-link-google_drive = Link my Drive
conversation-approval-link-google_sheets = Link my spreadsheets
conversation-approval-link-google_docs = Link my documents
conversation-approval-link-google_slides = Link my presentations
conversation-approval-link-outlook = Link my mailbox
conversation-approval-notNow = Not now
conversation-approval-alwaysTool = Always for this tool
conversation-approval-folder = In
conversation-approval-voiceBoth = You can also say “yes” or “no”.
conversation-approval-voiceNo = You can also say “no”; “yes” is given here.
conversation-approval-keysRun = Enter to run, Esc to refuse
conversation-approval-keysNo = Esc to refuse
conversation-approval-refused = The answer was not taken. Try again in a moment.
conversation-approval-unsent = Jarvis did not receive your answer.
conversation-answer-region = Jarvis's answer
conversation-answer-open = Enter to open it large
conversation-answer-request = Your request
conversation-answer-receipts = Actions by Jarvis
conversation-answer-interrupted = Answer stopped.
conversation-answer-failed = The answer failed.
conversation-answer-answering = Jarvis is answering
conversation-answer-answered = Jarvis has answered
conversation-answer-show = See the answer
conversation-exchanges-title = Latest exchanges
conversation-exchanges-allHistory = All history
conversation-microphone-cut = Mute the microphone
conversation-microphone-open = Unmute the microphone
conversation-microphone-talk = Speak
conversation-microphone-hold = Hold to speak
conversation-microphone-holdHint = To speak, hold down Space, Enter or the mouse button.
conversation-microphone-muted = Microphone muted
conversation-microphone-noDevice = No microphone
conversation-microphone-unavailable = Voice unavailable
conversation-microphone-starting = The voice is starting
conversation-microphone-refused = The microphone did not change. Try again in a moment.
conversation-microphone-unreachable = Jarvis is not responding: the microphone has not changed.
conversation-microphone-wakeRefused = Listening did not start. Try again in a moment.
conversation-microphone-wakeUnreachable = Jarvis is not responding: listening did not start.
conversation-files-attached = Attached files
conversation-files-remove = Remove { $name }
conversation-entry-open = Type
conversation-entry-attach = Attach files
conversation-entry-paste = Paste
conversation-entry-pasteFailed = Jarvis could not paste. Try Ctrl + V.
conversation-entry-pasteNothing = Nothing to paste: copy a text or an image.
conversation-entry-pasteFile = Only a text or a PNG or JPEG image can be pasted. Attach this file with +.
conversation-entry-saveFailed = Jarvis could not save the image. Paste it again and choose another folder.
conversation-entry-pickFailed = Jarvis could not open the file picker.
conversation-entry-label = Write to Jarvis
conversation-entry-placeholder = Type your request, Enter to send it
conversation-entry-send = Send
conversation-entry-stop = Stop
conversation-entry-unreachable = Jarvis is not responding: the request was not sent.
conversation-entry-modelUnavailable = The model is not ready: try again in a moment.
conversation-entry-updateInstalling = Jarvis is updating: try again in a moment.
conversation-entry-refused = Jarvis could not take the request.
conversation-suggestions-label = Suggested requests
conversation-voiceOutput-cut = Mute the sound
conversation-voiceOutput-restore = Restore the sound
conversation-voiceOutput-refused = The voice did not change. Try again in a moment.
conversation-voiceOutput-unreachable = Jarvis is not responding: the voice has not changed.
conversation-popups-close = Close
conversation-popups-refused = Jarvis could not do it. Try again in a moment.
conversation-popups-web-sources = Sources
conversation-popups-web-noLink = address cannot be opened
conversation-popups-screen-title = Look at the screen
conversation-popups-screen-modes-zone = Area
conversation-popups-screen-modes-window = Window
conversation-popups-screen-modes-screen = Entire screen
conversation-popups-screen-lookingArea = Jarvis is looking at the chosen area.
conversation-popups-file-since-seconds = a few seconds ago
conversation-popups-file-since-minute = a minute ago
conversation-popups-file-since-hour = an hour ago
conversation-popups-file-diff = Changed lines
conversation-popups-file-kinds-kept = unchanged
conversation-popups-file-kinds-removed = removed
conversation-popups-file-kinds-added = added
conversation-popups-file-undo = Undo the change
conversation-popups-file-undone = Change undone.
conversation-popups-file-open = Open the file
conversation-popups-office-tracked = Tracked changes on.
conversation-popups-office-list = Changes
conversation-popups-office-acceptAll = Accept all
conversation-popups-office-open = Open in Office
conversation-popups-office-cancel = Cancel
privacy-eraseTitle = Erase
privacy-memories = Memories
privacy-conversations = History
privacy-foldersTitle = Folders
privacy-dataFolder = Data
privacy-logs = Logs
privacy-open = Open
privacy-openFailed = Jarvis could not open the folder.
conversation-approval-untrusted = This step follows { $sources }: check that it is what you asked for.
conversation-approval-earlierId = This item comes from an earlier request: check that it is the right one.
conversation-answer-receiptsAlone = { $count ->
    [one] { $count } action
   *[other] { $count } actions
}
conversation-answer-receiptsMore = { $count ->
    [one] and { $count } more action
   *[other] and { $count } more actions
}
conversation-answer-receiptsNotDone = { $actions }, { $count ->
    [one] { $count } failed or refused
   *[other] { $count } failed or refused
}
conversation-popups-web-query = Search: { $query }
conversation-popups-web-cite = Source { $number }: { $title }
conversation-popups-web-unknownCite = Source { $number } not found
conversation-popups-file-title = Jarvis changed { $file }
conversation-popups-file-subtitle = In { $folder }, { $since }
conversation-popups-file-since-minutes = { $count ->
    [one] { $count } minute ago
   *[other] { $count } minutes ago
}
conversation-popups-file-since-hours = { $count ->
    [one] { $count } hour ago
   *[other] { $count } hours ago
}
conversation-popups-file-line = line { $line }
conversation-popups-office-changes = { $count ->
    [one] { $count } change in { $document }
   *[other] { $count } changes in { $document }
}
conversation-popups-office-showIn = Show in { $app }
conversation-popups-office-slideAdded = Slide { $slide } added to { $document }
conversation-suggestions-accounts-list_events = What's on my calendar?
conversation-suggestions-accounts-search_threads = Search my e-mails
