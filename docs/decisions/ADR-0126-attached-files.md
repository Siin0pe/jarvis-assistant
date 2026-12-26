# ADR-0126: A typed request carries the paths of its files, and the core opens them with the tools that read them

- Status: Proposed
- Date: 2026-12-23
- Tickets: JAR-465, JAR-461

## Context

The user wants to ask about a file without typing its path: a course, a spreadsheet, a photo, a capture just copied. `turn.submit` carried a text and nothing else. A first version (pull request #524) wrote a JSON block of paths and tool names inside the user's text: the history, the memory and the session's title then held words the user never wrote, and the HUD kept its own table of which plugin reads what, with its own size limits.

## Decision

1. **A typed field, paths alone.** `turn.submit { text, attachments }` and `UserInput::Text` hold `AttachedFiles`: at least one path, none empty, each once. The user's text stays as written. A request with no file is written as before, so a stored conversation still opens and no migration is needed.
2. **A path gives no right.** The gate judges each read as any other call: a protected folder is asked, a forbidden one refused.
3. **The core opens each file before the model reads the request** (`agent/run/attached.rs`), whatever its words. Left to the model, a file was opened only when it thought of it: tried with the 4B model in one long conversation, the same image was once not opened (another tool was called first), once opened and denied (« Je ne vois pas d'image attachée dans le message »), once described.
   - **The manifest says which tool opens what**: `opens` lists the extensions a tool reads (`files.read` the images and the usual texts, `docx.read_file`, `xlsx.read_file` and `pptx.read_file` theirs, `study.read_course` a PDF). It is accepted only for a tool that only reads and whose one path is an argument of its own (`ToolRules::check`), so attaching a file never changes anything. A connection's tools have no manifest: none is ever sent a file this way.
   - **It is a call like any other**: one plan for all the files, judged by the gate, shown in the turn, its output from outside flagged for the next steps (ADR-0030). It takes none of the model's 12 steps and needs no `tools.load`.
   - **An image goes in the user's own message**, right after the note that names it, which is where a vision model is given one. It came before as a message of its own after the tool's empty text, while the request still said that only paths were there.
   - **A text or a document is the result of its call**, never a part of the user's message: what it holds is not the user's words. An Excel file gives its sheets and their sizes, and the model asks for the cells.
   - **The rest stays a path**, with the note that asks the model to read it: a function that is off or set to « Jamais », a kind no tool lists.
   - **An image nobody can open is told by Jarvis itself**, before the model answers, with the reason: no running tool opens it, or the model in use has no vision projector (`say_unseen`). The note then asks the model to describe nothing and not to say it again. It did all the same, and worse: « je n'ai pas accès aux fichiers », false as soon as the function is on. So its answer goes out without the sentences that say it (`run/sight.rs`, `claims/sight.rs`); a sentence is left out only when every word of it is one that such a denial is made of, so a name, a number, another program, another refusal or what the user can do about it keeps it whole, and so does a draft or a quote. Once a tool ran, « je ne vois aucune photo » is its result, and stays. An image whose tool fails, too large or damaged, comes with the tool's reason, which the model tells.
   - **The core's reads are no act of the model** (`Retry::after_opening`): « je déplace la photo » with no call is asked again as in any request. What the answer tells of the file is no claim (`claims::Given::Files`): « le document a été modifié le 3 mars », a sentence it quotes, « j'ai ouvert le document ». A figure that changes, or a calculation, asked beside an opened file may come from it and is told. During a quiz, a file the core opened ends the wait for the answer, as another tool that ran does (ADR-0155); one the user refused to open leaves it. The names of the files are never the user's words: « Recette 45 minutes.pdf » gives a timer no length (`given/request.rs`). « Je ne vois pas d'image » is asked again once (`claims/unseen.rs`), and kept the second time.
   - The note holds the paths as JSON, so a file's name cannot leave its string. A name came with its file: an address in it was not given by the user (`agent/given.rs`). The core names no tool in it.
   - In the next turns the request comes back with its paths and the call that read them, not the content: « et la deuxième partie ? » or another question about the image makes the model read the file again. The same words about other files are another request.
4. **A request about an attached image is answered from that image** (`agent/run/on_image.rs`). Given the image in the request, the 4B model still called `screen.look`, in both tries of one long conversation, up to three times in a turn, and described the screen.
   - A tool whose manifest says `showsScreen` does not run in a turn whose request has an attached image, unless the words name the screen (« compare avec mon écran »); « cette capture d'écran », « ce screen » and « cet écran » name the image, « fais une capture d'écran et compare » the screen (`agent/attached/screen.rs`). An image of a kind no tool shows (HEIC, AVIF, TIFF) counts too. Nor does a call that opens the attached image again. The model reads why, and the user sees no step.
   - The second time in a row that an answer holds nothing but such calls (`HELD_MAX`, proposed), the tools leave the request: the model can only answer, and its answer is judged as any other (`Retry`). That one costs a whole reading of the conversation, as below, and another at the next turn.
   - The list of tools stays the same. Without `screen.look` in it, the server would read the whole conversation again, before this answer and before the next one: 13,500 tokens in the conversation of the two tries, at about 500 tokens per second. A call held back costs one short step, about a second.
   - The images of the request stay in it until the answer: the tools' older images leave first (`prompt::bound`). In the second try, three captures and a second reading had pushed the attached image out before the last step.
5. **A text sent with files is always a request**, never an answer to a card nor a command said without the model: « oui » beside a document answers nothing.
6. **10 files at most in a request** (`FILES_MAX`), refused by the core with its reason. A turn has 12 steps (spec §6.2): files the model has to read itself, one per step, leave two to answer. **Of these, 4 images at most** (`IMAGES_MAX`), told by their extension: the images of a turn, attached or read, take half of the conversation's room, which holds 4 at 1,280 tokens each when the tools take all their half. Past it, the tools' older images leave the request, the newest excepted, then those of the request. When that happens (an image under another name, a smaller context, tools loaded on the way), the note left in its place asks the model to say which images it answers about.
7. **The HUD holds no limit and no list of types.** A file too large or of an unknown kind is refused by the tool that opens it, in the answer.
8. **`files.read` also shows an image**: PNG, JPEG, WebP, GIF (its first frame) or BMP. What is valid UTF-8 is text; the rest is told by its bytes (`infer`), never by its name. Every image is decoded there, put on white where it is transparent, brought within the 1,280 visual tokens the projector reads at most (`PIXELS_MAX`) and turned upright as the phone that took it says, in this order, so that one image is held whole and never a copy of it. Past 256 MiB once decoded (`DECODED_MAX_BYTES`, proposed: 89 million pixels in three colours) it is refused, and the answer can tell the user to save a smaller copy. With the library's limit, twice that, and the size changed last, a file of 550 KB took 907 MB at its peak; the most measured is now 540 MB, for a JPEG at the bound. It goes as a PNG, or as a JPEG past 1 MiB (`PNG_MAX_BYTES`, proposed): the history keeps what is sent, and llama-server decodes a picture whole before it makes it smaller. It also reads a WebP only when built with a video decoder. Another kind (HEIC, AVIF, TIFF) is refused with its name and the kinds that work, so the answer can tell the user what to do.
9. **The core reads a long file whole, in parts** (`agent/run/long_file.rs`). A tool gives the text of its file whole: `files.read` opens up to 8 MiB (`READ_MAX_BYTES`), and only the core knows what the request can hold. A first version had `files.read` give parts of 12 KiB, each with a note that said which one it was and how to ask for the next. Tried in the application on a text of 104 KB, it read part 1 of 9 in each of 6 answers and spoke of the whole file: « aucune mention de réunion », with the date in the middle.
   - It holds for any call of a tool that opens files (`opens`, `PlanGate::reads_file`): the file attached, the one the model reads itself (« t'es sur ? regarde tout le fichier »), a text, a Word file, a PDF.
   - **A text that fits is given as it is**: half of what the conversation has once the tools have their share, as `prompt::bound` gives any result, shared between the files of one plan. The first takes what it needs, as long as 4,000 bytes stay for each of the next.
   - **A longer one is read part by part**, each in a request of its own, with no tool and none of the conversation: 24,000 bytes at 32,768 tokens (`PromptBudget::part_bytes`, proposed). The model copies from it the sentences that help to answer the request, given with the two before it (1,500 bytes of each at most), or says that there are none. The answer comes from these sentences. It copies and does not take notes: asked for notes, the 4B model wrote of a part without the date that no meeting was mentioned, or gave another date.
   - **A turn reads 256 KiB this way at most** (`TURN_MAX_BYTES`, proposed). Past it, Jarvis says itself that it reads only the beginning (`say_partly_read`), before the answer, and the model is told never to say that the file does not hold something.
   - The user hears that the file is long and is read whole, and its step shows the part under way (`tool.progress`). The step's result is what the model reads, never the megabytes of the file.
   - **`files.write` refuses to drop more than half of a file of more than 2,000 bytes** (`LONG_BYTES`, proposed). It asks nothing by default, and a model that has only some sentences of a file, or a result shortened since, writes them back as the whole. The plugin compares the two texts itself, so it holds in a later turn and after a move too, where a list of the files read in this turn, tried first, did not. A result of which less than half was cut can still be written back, and a short file can still lose its text. A wish to empty or to shorten a long file is refused too: the new text goes in another file.
   - The same text read again in the turn gives the same sentences at once. In another turn, it is read again, for another request.
10. **The core shortens the oldest long result first.** A turn that reads several files passes the context after a few: the one just read stays whole, the first ones are cut (`agent::prompt::bound`).
11. **A pasted image becomes a file the user places**, since a request carries paths. The page gives the bytes to one command of the shell, `save_image`, which takes a PNG or a JPEG only, opens the system's save dialog, writes the file and answers its path. A name already taken is replaced whole, since the dialog asked the user. A copy that holds a text and its picture, as Word's and Excel's, pastes the text.
12. **Files can be sent alone.** The text is then empty: the history names the request by its files (`UserInput::preview`), the memory keeps nothing, and the core tells the model that the user wrote nothing and wants to know what the files hold (`FILES_ALONE`).

## Options rejected

- **The opening left to the model**, with a firmer note: it was the first version, and no wording makes a model call a tool every time.
- **A table of kinds and tools in the core**: the core knows no plugin.
- **Only asking again an answer that denies the image**: a denial has many wordings, and the user waits twice. It is kept as a net, for the usual wordings.
- **`screen.look` taken out of the tools of the turn**: the whole conversation is read again, twice, for the same result.
- **A firmer note, or a description of `screen.look` that excludes attached images**: a wording the model may ignore, as it did the image.
- **The content in the command**: megabytes through the webview and the history, and a second way to read a file that the gate would not see.
- **Paths inside the text**: the first version, for the reasons above.
- **A plugin chosen by the HUD from the extension**: a copy of what each manifest says, wrong as soon as a plugin changes.
- **The pasted image in a folder of Jarvis's**: files the user does not see pile up, and the tools cannot read the data folder.
- **A higher limit, the text in one piece**: the core cuts a result to half of the conversation's room, so the end of the file would never reach the model, however large the limit.
- **A note that says which part was read, or a line « lu : partie 1 sur 9 » under the answer**: the first did not hold the model, and the second leaves the wrong answer above it.
- **The next parts put one after the other in the conversation**: two fit, and each new one pushes out the one before.
- **Only the passages that hold the words of the request**: at once, but « déplacer » misses « reportée au 14 », and a summary has no word to look for.
- **`text-splitter` to cut the parts**: a function of twelve lines does it, at the end of a line and never inside a character, where the crate brings Unicode segmentation tables.
- **Another instruction, so that the model does not deny seeing images**: three were tried on the 4B model. It promised to look later, opened a page of settings or paused the listening.
- **The page writes the pasted image** (`fs:allow-write-file`): a page taken over could write over any file the user attached, and a name the user agreed to replace had to be refused.
- **A question put in the user's mouth** (« Que contient ce fichier ? ») for files sent alone: the history and the memory would hold words the user never wrote.
- **PNG and JPEG sent as they are**: four photos would put tens of megabytes in the history and in each snapshot of the conversation, and a file of 1 MB can claim a gigabyte of pixels.

## Consequences

- Every attached file is read, even when the request does not need it (« déplace cette photo »). Encoding one image took about 8 seconds on an RX 6800 XT with Vulkan, measured on two turns; a model that read the image paid it already.
- A step asked in a turn with a file that was read is always flagged as coming after text from outside.
- Whether the image is now seen every time is not measured: `scripts/s1-bench/attached-bench.mjs` compares the two layouts in a new and in a long conversation, and a follow-up question, where the model still has to read the file again.
- Whether the image is described right, once nothing else can be, is not measured either.
- The words that name the screen are a short list in two languages (`agent/attached/screen.rs`): a request that means the screen in other words (« compare avec ce que j'ai devant moi ») is answered from the image alone.
- Beside a file, « La photo a été déplacée. » with no call is no longer caught: nothing tells it from a fact read in the file. « J'ai déplacé la photo » still is.
- What a file holds is given for its own request only. For three exchanges after, a request with no file of its own is told that the model no longer sees it and opens it again first (`agent/run/opened_earlier.rs`): « et la couleur du fond ? » was answered from the last answer, with an invented colour. Tried with the 9B model on a processor, over four such requests, it opened the file 19 times of 20 instead of 4 of 16, and not once for « merci », the time or an application. Not while a quiz waits for its answer, nor for an image when the model has no projector; one moved or deleted since is not found, and the answer says so. It costs a new reading, a minute for a long file, even when the last answer already said it.
- `PROTOCOL_VERSION` is 75.
- The page writes no file, and `tauri-plugin-fs` is not registered: the scope it would check is shared by the paths chosen to open and to save ([security rules](../rules/security.md)).
- The plugins that read files are off by default: with « Fichiers » off, Jarvis says that it could not open the image; for a text, the model says so.
- A long file costs its whole reading at each question about it: about 30,000 tokens for 104 KB, a minute at 500 tokens per second. The conversation is not read again for it: llama-server keeps it in memory while the parts are read (checked with b13098 and the 4B model).
- The answer of a long file rests on what the model copied of each part: a sentence it missed is missing, and a total, a translation or a correction of the whole file cannot come from it.
- Past 256 KiB, the end of a file is not read, whatever the question.
- The sentences left out after « Je n'ai pas pu ouvrir… » are found by a short list of words in two languages (`claims/sight.rs`): said in other words, or beside something else in the sentence, one may still go out. The other way round, once a tool failed on another image, « je ne peux pas ouvrir cette photo » is left out too: only the step then shows the failure. So may « je ne peux pas ouvrir les fichiers » once a tool ran in the turn, where it may be a real failure, and in the wrap-up of a turn that used all its steps.
- A model the user brought without a vision projector cannot see an image, as with the screen's captures.

## Not decided here

- Dropping files on the window.
- HEIC, AVIF and TIFF images.
- Sound and video.

## Sources

- [`tauri-plugin-dialog` 2.9.0](https://docs.rs/crate/tauri-plugin-dialog/2.9.0/source/src/commands.rs): `open` and `save` add the chosen path to the `fs` scope.
- [`tauri-plugin-fs` 2.8.0](https://docs.rs/crate/tauri-plugin-fs/2.8.0/source/src/commands.rs): `write_file` checks that one scope, the reason it is not used.
- [`infer` 0.22](https://docs.rs/infer/0.22.0/infer/): types told by their signature.
- [`image` 0.25.10](https://docs.rs/image/0.25.10/image/struct.Limits.html): the reader's default limits hold a decode to 512 MiB.
- [llama.cpp b13098, `mtmd-helper.cpp`](https://github.com/ggml-org/llama.cpp/blob/b13098/tools/mtmd/mtmd-helper.cpp): `stb_image`, and WebP through the video decoder.
