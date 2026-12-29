# The core's catalogue (ADR-0175): what Jarvis shows and says.
paused = Pausing.
here = Yes, I'm here.
goodbye = Goodbye.
nothing-said = I haven't answered anything yet.
still-answering = I'm not done answering yet.
confirm-on-screen = Confirm that one on screen.
no-card-open = I hadn't asked you anything.
unclear-answer = I didn't understand your answer.
new-conversation = New conversation.
voice-off = My voice is off: I'll answer in writing.
voice-on = My voice is back on.
relaunching = Restarting it.
model-not-ready = The model isn't ready yet.
too-many-files = I take 10 files at most per request.
too-many-images = I look at 4 images at most per request.
images-unseen = I can't see { $names }: the chosen model does not read images.
images-not-opened = I couldn't open { $names }: check in Functions that reading files is turned on.
long-file-reading = It's a long file, I'm reading all of it.
long-file-partly-read = { $name } is too long for me to read whole: I'm only reading its beginning.
update-installing = Jarvis is updating: ask again in a moment.
voice-cannot-speak = This voice cannot speak right now.
voices-unreadable = The installed voices cannot be read.
theme-not-recorded = The theme applies, but it will be lost at the next start.
model-down = The model is down. Restart it in the settings.
working-on-it = I'm on it.
part-not-read = Part of it isn't read out: answer on screen.
voice-on-not-recorded = My voice is back on, but it will be off at the next start.
voice-off-not-recorded = My voice is off, but it will be back at the next start.
push-to-talk-on = Push to talk is on: hold Space in my window to speak to me.
microphone-off = My microphone is off: turn it back on from the main screen.
voice-settings-refused = The settings apply, except the voice's.
settings-not-recorded = The settings apply, but I could not save them: they will be lost at the next start.
model-switch-refused = I could not switch the model.
permissions-not-saved = I could not save the permissions: they apply until Jarvis closes.
memory-refusal-empty = Write the text of the memory.
memory-refusal-preference-too-long = A preference holds { $max } characters at most: shorten it.
memory-refusal-procedure-too-long = A procedure holds { $max } characters at most: shorten it.
memory-refusal-too-long = This text is too long: shorten it.
preference-noted = Noted: { $text }. To forget it, open the memory settings.
procedure-noted = Procedure noted for “{ $task }”. To edit or forget it, open the memory settings.
tool-quoted = “{ $label }”
setting-changed-notice = I changed the { $name } { $from } to { $after }. To undo it, ask me to put "{ $before }" back, or use the settings screen.
setting-from =
    { $vowel ->
        [yes] from { $value }
       *[no] from { $value }
    }
answer-cut-too-long = I'll stop there, it was too long. Ask me for the rest if you want.
request-too-long = That is too long for me. Make your request shorter.
not-done-yet = I haven't done it yet.
declined = Okay, I won't do it.
mail-correction-draft = Correction: it is a draft, it is not sent.
mail-correction-not-sent = Correction: no e-mail was sent.
mail-correction-not-written = Correction: no e-mail was created.
mail-link-hint = Link your mailbox in Functions first.
answer-not-counted = That hasn't been counted.
question-still = The question is still: { $question }
profile-stayed = The model “{ $next }” could not start, I am staying on “{ $previous }”.
profile-neither = Neither the model “{ $next }” nor “{ $previous }” could start.
profile-not-recorded = I switched to the model “{ $next }”, but I will be back on the old one at the next start.
profile-switch-failed = The model switch failed.
profile-restart-failed = The model “{ $profile }” could not start again.
profile-smaller-context = The model “{ $profile }” did not start with a { $asked }k context, I am back to 32k.
profile-start-failed = The model “{ $profile }” could not start.
plugin-given-up = The { $name } plugin stopped answering, I turned it off. Do you want me to restart it?
plugin-given-up-again = The { $name } plugin crashed again right away: I'm leaving it off.
plugin-not-recorded = The { $name } plugin will go back to its old setting at the next start.
plugins-also-disabled = I also turned off { $names }.
list-and = { $rest } and { $last }
tool-ui-show = Show a view
tool-listen-pause = Pause
tool-turn-stop = Stop talking
tool-load-skill = Read a skill
tool-settings-get = Read the settings
tool-settings-set = Change a setting
tool-memory-remember = Remember a preference or procedure
tool-plugins-list = List the plugins
tool-plugins-enable = Turn on a plugin
tool-connections-find = Find a server
tool-connections-add = Add a connection
tool-connections-link = Link an account
tool-tools-load = Load tools
remembered-receipt = Remembered: "{ $text }"
remember-step = Remember "{ $text }"
procedure-remembered-receipt = Procedure remembered for “{ $task }”
remember-procedure-step = Remember the procedure for “{ $task }”
plugin-turned-on = Plugin turned on
turn-on-plugin = Turn on the plugin { $plugin }
turn-on-named-plugin = Turn on the { $name } plugin
account-linked = Account linked: { $name }
account-link = Link { $name }
account-google-calendar = Google Calendar
account-outlook-calendar = Outlook Calendar
account-awaited = Waiting for you to sign in to { $name } in your browser. To stop waiting, say « Jarvis, stop ».
connection-card = Add the { $host } connection. It can read and change what your account gives it access to.
connection-added = Connection added: { $host }
connection-add = Add the { $host } connection
link-gmail-title = Link your Gmail mailbox
link-gmail-gives = I will be able to read and sort your e-mails, write drafts, and send an e-mail with your approval each time. If Google asks, its page opens in your browser, then I go on with your request.
link-outlook-title = Link your Outlook mailbox
link-outlook-gives = I will be able to read your e-mails, write drafts, and send an e-mail with your approval each time. Microsoft's page opens in your browser, then I go on with your request.
link-outlook-calendar-title = Link your Outlook calendar
link-outlook-calendar-gives = I will be able to read your events, create and change them. Microsoft's page opens in your browser, then I go on with your request.
link-calendar-title = Link your Google Calendar
link-calendar-gives = I will be able to read your events, create and change them, and answer invitations. If Google asks, its page opens in your browser, then I go on with your request.
link-drive-title = Link your Google Drive
link-drive-gives = I will be able to search and read your files, create some, and change those I created. Sharing a file or moving it to the bin will ask for your approval each time. If Google asks, its page opens in your browser, then I go on with your request.
link-sheets-title = Link your Google Sheets
link-sheets-gives = I will be able to read your spreadsheets and write in them. Writing a formula or clearing cells will ask for your approval each time. If Google asks, its page opens in your browser, then I go on with your request.
link-docs-title = Link your Google Docs
link-docs-gives = I will be able to read your documents and add text to them. Replacing text will ask for your approval each time. If Google asks, its page opens in your browser, then I go on with your request.
link-slides-title = Link your Google Slides
link-slides-gives = I will be able to read your presentations and add slides to them. Replacing text will ask for your approval each time. If Google asks, its page opens in your browser, then I go on with your request.
name-after = : “{ $name }”
plan-start = I will { $steps }
plan-ask = , shall I?
use-a-tool = Use a tool
said-holds-one = { $said }, which holds the protected folder { $folder }
said-holds-several = { $said }, which holds the protected folders { $folders }
summary-holds-one = { $summary } (holds the protected folder { $folder })
summary-holds-several = { $summary } (holds the protected folders { $folders })
with-content = { $step } and everything in it
lost-without-bin = , for good if the recycle bin is off or too small
delete-folder = Delete a folder and everything in it
folder-deletion-switch = Delete folders that are not empty
receipt-sent = { $done } to { $to }
receipt-done = Done: { $step }
action-online = An action online
action-unknown = An action
local-action-done = Done: An action
online-action-done = Done: An action online
use-tool-online = Use “{ $tool }” online
mail-send = Send an email to { $to }
mail-forward = Forward an email to { $to }
field-line = { $label }: { $value }
field-to = To
field-cc = Cc
field-bcc = Bcc
field-subject = Subject
field-reply = In reply to the mail
replacement =
    Replace: { $find }
    With: { $replace }
replacement-empty =
    Replace: { $find }
    With: (empty)
doc-append = Add text to the end of “{ $name }” (first tab)
doc-replace = Replace every occurrence in “{ $name }”
slide-replace = Replace every occurrence in “{ $name }”, matching case
slide-add = Add a slide at the end of “{ $name }”
slide-added-text =
    Title: { $title }
    Text: { $text }
role-view = view
role-comment = comment
role-edit = edit
file-create = Create a file
file-create-named = Create the file “{ $title }”
file-type = Type: { $mime }
file-copy-as = Copy “{ $file }” as “{ $title }”
file-copy = Copy “{ $file }”
file-rename = Rename “{ $file }” to “{ $title }”
file-update = Update “{ $file }”
file-new-name = New name: { $title }
file-description-cleared = Description: (cleared)
file-description = Description: { $description }
file-starred = Starred: yes
file-unstarred = Starred: no
file-share = Share “{ $file }” with { $email } ({ $role })
file-share-detail =
    File: { $file }
    With: { $email }
    Access: { $role }
file-trash = Move “{ $file }” to the trash
cells-clear =
    { $count ->
        [1] Clear cells of “{ $name }” (range { $ranges })
       *[other] Clear cells of “{ $name }” (ranges { $ranges })
    }
rows-append =
    { $count ->
        [1] Add a row to “{ $name }” (range { $range })
       *[other] Add { $count } rows to “{ $name }” (range { $range })
    }
cells-write = Write cells of “{ $name }” (range { $range })
formulas-write =
    { $count ->
        [1] Write a formula in “{ $name }” (range { $range })
       *[other] Write formulas in “{ $name }” (range { $range })
    }
cell-unchanged = (unchanged)
cell-empty = (empty)
step-set-setting = set the { $name } to { $value }
value-on = on
value-off = off
value-none = none
value-default = default
value-dark = dark
value-light-theme = light
value-language = { $code ->
    [fr] French
    [en] English
   *[other] { $code }
}
value-beta = beta
value-stable = stable
value-left = left
value-top = top
value-right = right
value-full-screen = full screen
value-borderless = borderless window
value-windowed = windowed
value-medium = medium
value-heavy = heavy
value-fast = fast
value-precise = precise
value-automatic = automatic
value-processor = processor
value-light-model = light
value-standard = standard
question-with-before = Change a setting, { $name }: { $after } (before: { $before })
question-setting = Change a setting, { $name }: { $after }
setting-in-place = Setting in place, { $name }: { $after }
setting-asked = Setting asked for, { $name }: { $after }
decimal-number = { $whole }.{ $fraction }
seconds-said =
    { $seconds ->
        [one] { $number } second
       *[other] { $number } seconds
    }
key-shift = Shift
key-space = Space
key-enter = Enter
key-escape = Esc
key-delete = Delete
key-numpad = Numpad { $digit }
hours-range = { $start } to { $end }
setting-language = answer language
setting-voice-output = spoken answers
setting-voice-fr = French voice
setting-voice-en = English voice
setting-theme = theme
setting-profile = model
setting-thinking = thinking mode
setting-input-device = microphone
setting-echo-cancellation = echo cancellation
setting-recognition-model = recognition model
setting-screen-reading = screen reading
setting-context-size = context size
setting-graphics = model's graphics card
setting-wake-word = "Jarvis" wake word
setting-push-to-talk = push to talk
setting-idle-timeout-ms = wait after "Jarvis"
setting-follow-up-ms = listening after an answer
setting-auto-pause-ms = return to rest
setting-quiet-hours = quiet hours
setting-reduced-motion = reduced motion
setting-show-telemetry = CPU and GPU readings shown
setting-function-bar = position of the functions bar
setting-display-mode = display mode
setting-minimal-view = minimal view
setting-shortcut-wake = wake shortcut
setting-shortcut-pause = pause shortcut
setting-shortcut-stop = stop shortcut
setting-memory = memory of my requests
setting-auto-update-check = update checks
setting-update-channel = update channel
calendar-create-event-step = Create an event
calendar-create-event-done = Event created
calendar-update-event-step = Change an event
calendar-update-event-done = Event changed
calendar-delete-event-step = Delete an event
calendar-delete-event-done = Event deleted
calendar-respond-to-event-step = Answer an invitation
calendar-respond-to-event-done = Invitation answered
gmail-create-draft-step = Create a draft
gmail-create-draft-done = Draft created
outlook-create-draft-step = Create a draft
outlook-create-draft-done = Draft created
outlook-send-message-step = Send an e-mail
outlook-send-message-done = E-mail sent
gmail-update-draft-step = Change a draft
gmail-update-draft-done = Draft changed
gmail-send-message-step = Send an email
gmail-send-message-done = Email sent
gmail-reply-step = Answer an email
gmail-reply-done = Answer sent
gmail-forward-step = Forward an email
gmail-forward-done = Email forwarded
gmail-create-label-step = Create a label
gmail-create-label-done = Label created
gmail-update-label-step = Change a label
gmail-update-label-done = Label changed
gmail-create-filter-step = Create an email filter
gmail-create-filter-done = Email filter created
gmail-update-message-labels-step = Change an email's labels
gmail-update-message-labels-done = Email labels changed
gmail-label-message-step = Label an email
gmail-label-message-done = Email labelled
gmail-label-thread-step = Label a conversation
gmail-label-thread-done = Conversation labelled
gmail-unlabel-message-step = Remove a label from an email
gmail-unlabel-message-done = Label removed from the email
gmail-unlabel-thread-step = Remove a label from a conversation
gmail-unlabel-thread-done = Label removed from the conversation
gmail-mark-message-spam-step = Mark an email as spam
gmail-mark-message-spam-done = Email marked as spam
gmail-mark-thread-spam-step = Mark a conversation as spam
gmail-mark-thread-spam-done = Conversation marked as spam
gmail-unmark-message-spam-step = Take an email out of spam
gmail-unmark-message-spam-done = Email taken out of spam
gmail-unmark-thread-spam-step = Take a conversation out of spam
gmail-unmark-thread-spam-done = Conversation taken out of spam
gmail-trash-message-step = Move an email to the trash
gmail-trash-message-done = Email moved to the trash
gmail-trash-thread-step = Move a conversation to the trash
gmail-trash-thread-done = Conversation moved to the trash
gmail-untrash-message-step = Take an email out of the trash
gmail-untrash-message-done = Email taken out of the trash
gmail-untrash-thread-step = Take a conversation out of the trash
gmail-untrash-thread-done = Conversation taken out of the trash
drive-create-file-step = Create a file
drive-create-file-done = File created
drive-copy-file-step = Copy a file
drive-copy-file-done = File copied
drive-update-file-step = Change a file
drive-update-file-done = File changed
drive-share-file-step = Share a file
drive-share-file-done = File shared
drive-trash-file-step = Move a file to the trash
drive-trash-file-done = File moved to the trash
sheets-append-values-step = Add rows to a spreadsheet
sheets-append-values-done = Rows added to the spreadsheet
sheets-update-values-step = Write in a spreadsheet
sheets-update-values-done = Cells written in the spreadsheet
sheets-update-formulas-step = Write formulas in a spreadsheet
sheets-update-formulas-done = Formulas written in the spreadsheet
sheets-batch-clear-values-step = Empty cells of a spreadsheet
sheets-batch-clear-values-done = Cells of the spreadsheet emptied
docs-append-to-doc-step = Add text to a document
docs-append-to-doc-done = Text added to the document
docs-replace-in-doc-step = Replace text in a document
docs-replace-in-doc-done = Replacement run in the document
slides-add-slide-step = Add a slide to a presentation
slides-add-slide-done = Slide added to the presentation
slides-replace-in-slides-step = Replace text in a presentation
slides-replace-in-slides-done = Replacement run in the presentation
