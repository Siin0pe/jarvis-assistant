# ADR-0179: A long file is read whole, in parts, by the core

- Status: Proposed; point 4 superseded by [ADR-0220](ADR-0220-part-notes-kept-as-written.md); the wait sentence of point 6 superseded by [ADR-0231](ADR-0231-no-fixed-phrase-while-jarvis-works.md)
- Date: 2026-12-28
- Ticket: JAR-762
- Amends: the limit of a text that is read, point 8 of [ADR-0063](ADR-0063-files-plugin.md); completes [ADR-0126](ADR-0126-attached-files.md)

## Context

[ADR-0126](ADR-0126-attached-files.md) has the core open the files of a request before the model reads it. A text longer than half of the conversation's room was cut there (`agent::prompt::bound`), and one past 256 KiB was refused by `files.read`. Given the start of a long file, a small model answers as if it were the whole, whatever a note tells it.

A first version had `files.read` give parts of 12 KiB, each with a note that said which one it was and how to ask for the next. Tried in the application on a text of 104 KB, it read part 1 of 9 in each of 6 answers and spoke of the whole file: « aucune mention de réunion », with the date in the middle.

## Decision

1. **A tool gives the text of its file whole, and the core reads it** (`agent/run/long_file.rs`): only the core knows what the request can hold. `files.read` opens a text up to 8 MiB (`READ_MAX_BYTES`), as an image. It holds for any call of a tool that opens files (`opens`, `PlanGate::reads_file`): the file attached, the one the model reads itself (« t'es sur ? regarde tout le fichier »), a text, a Word file, a PDF.
2. **A text that fits is given as it is**: half of what the conversation has once the tools have their share (`PromptBudget::result_bytes`), as `prompt::bound` gives any result, shared between the files of one plan. The first takes what it needs, as long as 4,000 bytes stay for each of the next (`NEXT_FILE_BYTES`, proposed), 900 of its share kept for the note before what the parts gave (`NOTE_BYTES`, proposed). The tools open the files side by side ([ADR-0168](ADR-0168-parallel-adjacent-reads-in-a-plan.md)); the core then reads the long ones one after the other, in the order of the calls, since the room is shared in that order.
3. **A longer one is read part by part**, each in a request of its own, with no tool and none of the conversation: 24,000 bytes at 32,768 tokens (`PromptBudget::part_bytes`, proposed: figures take up to a token a byte, three times the estimate, and such a part still fits). The model says in one or two sentences what it is about, whatever the request, then copies the sentences that help to answer the request, given with the two before it (`EARLIER_REQUESTS`, 1,500 bytes of each at most, `REQUEST_MAX_BYTES`, proposed). The answer comes from these.
   - What helps is copied, not noted: asked for notes, the 4B model wrote of a part without the date that no meeting was mentioned, or gave another date.
   - What the part is about is always asked: left to say that a part gives nothing, the 9B model said so in 6 readings of 6, over two parts, for « résume ce fichier et rappelle-moi d'appeler le garage », and the answer had nothing to sum up.
   - The model is not told that the file is too long to be shown: it repeated to the user that it could not read it.
   - When a part has room for one of the two only, as with many long files at once, the copied sentences stay (200 bytes at least, `COPIED_MIN_BYTES`) and what the part is about goes (600 bytes waited for at most, `ABOUT_BYTES`, where 216 was the most measured; both proposed).
4. **The core keeps a copied sentence only when the part holds it** (`long_file/notes.rs`, proposed): all its numbers, and two thirds of its runs of three words (`RUN`), or, for a table's row between bars, all its words in order, with one other word at most for each bar; 20 lines are looked for at most (`LINES_MAX`). The 4B model gave back its own instructions, or wrote « La réunion est de déplacée à aujourd'hui. » for a part that names no meeting: the lines copied from a part had 94 % of their runs in it, those that were not 59 % at most. « 1240 » is not « 1 240 »: such a line is left out. A changed word that is not a number is not seen (« jeudi » for « vendredi »), nor is a line on what the part is about that is wrong.
5. **A turn reads 256 KiB this way at most** (`TURN_MAX_BYTES`, proposed: what `study.read_course` gives at most, about two minutes at 500 tokens per second). Past it, Jarvis says itself that it reads only the beginning (`say_partly_read`), before the answer, and the model is told never to say that the file does not hold something.
6. **The user sees it happen**: Jarvis says that the file is long and is read whole, as the wait of that call (`say_reading_whole`), under the rules of any wait: once a turn, and not after other words of it ([ADR-0108](ADR-0108-slow-tool-says-its-wait.md)). A sheet or a slide is not the whole file, so this is not said of one. Its step shows the part under way (`tool.progress`) and lasts until the last one. The step's result is what the model reads, never the megabytes of the file.
7. **Lines named by their place are given as they are** (`long_file/lines.rs`): « garde les 50 premières lignes », « la ligne 120 ». Before any part, the model says which lines the request names, in a short request without the file (`WHICH_LINES`), and only if it names some, whether it also needs the rest of the file (`REST_TOO`): about 290 and 180 tokens, once a turn, for a file too long only. The core cuts these lines from the text the tool gave.
   - Alone, with no note beside them, when they are all the request needs: the parts are not read at all. Else after the notes: before them, the 9B model gave the lines and forgot the summary asked for with them.
   - Lines past the room are left out, whole, from the far end, and Jarvis says itself how many it takes (`say_lines_cut`). When not one fits, the file is read in parts, and the model is told that they are too long to be given. Lines asked for past the end of the file are told missing.
   - Not for a workbook or a presentation (`has_lines`): their text gives a cell or a shape a line, so « les 50 premières lignes » would be 50 cells called rows. Nor, for a PDF of more than 256 KiB of text, for lines that go to its end (`may_lack_its_end`): `study.read_course` stops there, so its last lines are not those of the file. A PDF is told as read to its beginning only, as before, and its lines as « at least » so many.
   - Alone only when the plan opens no other file, and none was opened before it in the turn: one answer serves them all, so « les 3 premières lignes de l'un, et résume l'autre » would leave the second unread. Beside another file, even short or an image, a long one is read in parts too. The files attached open in one plan; when the model opens files one after the other, nothing says at the first that another will come: its lines may be all that is read of it.
   - The two answers are the most likely ones (`Sampling::MostLikely`, a temperature of 0), so that a request is always understood the same way. Of 33 requests written after the instructions were fixed, French and English, 17 naming lines and 16 not (« résume en 3 lignes », « les 5 points importants »), the 9B model placed all 33 right; asked with the server's own chance, it missed 8 of about 100 of an earlier set. An answer in another form than those asked for has the file read whole. So has a number that reads two ways: « 1 200 » or « lignes 100 150 » in the request or the two before it (`is_ambiguous`), where the model is not asked, or « FIRST 1 200 » in the answer, unless these requests write 1 and 200 in figures and not 1200. No line is given then.
8. **The same text read again in the turn gives the same sentences at once.** In another turn, it is read again, for another request.
9. **`files.write` refuses to drop more than half of a file of more than 2,000 bytes** (`LONG_BYTES`, proposed). It asks nothing by default, and a model that has only some sentences of a file, or a result shortened since, writes them back as the whole. The plugin compares the two texts itself, so it holds in a later turn and after a move too, where a list of the files read in this turn, tried first, did not.

## Options rejected

- **A higher limit, the text in one piece**: the core cuts a result to half of the conversation's room, so the end of the file would never reach the model, however large the limit.
- **A note that says which part was read, or a line « lu : partie 1 sur 9 » under the answer**: the first did not hold the model, and the second leaves the wrong answer above it.
- **The next parts put one after the other in the conversation**: two fit, and each new one pushes out the one before.
- **Only the passages that hold the words of the request**: at once, but « déplacer » misses « reportée au 14 », and a summary has no word to look for.
- **Notes alone, with words that say they are not the file's lines**: asked « garde que les 3 premieres lignes de ce fichier » in the application, the 9B model wrote sentences of the notes in a new file as those lines.
- **The first and last lines beside the notes, 3,000 bytes each**: right for the first three, but for « les 50 premières » the 9B model gave the 12 it had, then notes, and called them the 50, 2 times of 2 in the application, though told to say how many it had and to write no file.
- **A range of lines in `files.read`**: the 9B model asked for it for line 120, but answered « les 50 premières » and « les 10 dernières » from what it already had, with or without the first and last lines beside the notes. It also costs words in every request, and serves text files only.
- **Lines found in the request by a list of words**: « la 300 à la 310 » holds none, and each language needs its own.
- **`text-splitter` to cut the parts**: a function of twelve lines does it, at the end of a line and never inside a character, where the crate brings Unicode segmentation tables.

## Consequences

- A long file costs its whole reading at each question about it: about 30,000 tokens for 104 KB, a minute at 500 tokens per second. The conversation is not read again for it: llama-server keeps it in memory while the parts are read (checked with b13098 and the 4B model).
- The answer of a long file rests on what the model said and copied of each part: a sentence it missed is missing, what a part is about is in the model's words, and a total, a translation or a correction of the whole file cannot come from it.
- **A revision sheet or exercises made from a long course rest on a few sentences of each part, without their page numbers**: nothing asks the model to copy `[Page N]`. Before, they rested on the start of the course, cut at half of the room, with its pages. Not measured. A course that fits is given whole, as before.
- A part comes in the message that holds the user's request, told apart by one line. A file that imitates a request can bend what is said of its part, and « what the part is about » is not checked. It gains no right: the request has no tool, the result stays a tool's, and the turn is flagged as having read text from outside.
- A part the model server fails to read, or the question of which lines it fails to answer, fails the turn, with no second try. Quick reads called after a long file run beside it, but their results come after its parts, since results keep the order of the calls, and are lost with the turn if it fails.
- Two long files of one request are read one after the other, so their minutes add up.
- A result of which less than half was cut can still be written back over its file, and a short file can still lose its text. A wish to empty or to shorten a long file is refused too: the new text goes in another file.
- **Lines are those of the text the tool gives**: those of a PDF start with the title and « [Page 1] » its plugin writes, and a blank line counts. A Word file of more than 256 KiB of text that the model reads as a course has its last lines wrong; attached, it does not go that way.
- One answer serves all the long files of a turn: lines that differ from one file to the other are not told apart. Two sets of lines in one request (« les 3 premières et les 5 dernières ») are not either: the file is read in parts, or one set only is given.
- A range that ends on a number of three figures is given only when both ends are written in figures: « jusqu'à la ligne 200 », « et les 50 suivantes » or « lignes cent à cent cinquante » have the file read whole. Any number counts, « 1 200 € » in an earlier request too.
- A wrong number in an answer of the right form is not seen: « FIRST 200 » for « les 1200 premières », or « FIRST 1 200 » for « les mille deux cents premières » after « lignes 1 à 200 ». Not met in the measures.
- A document read where it is open, in Word, Excel or PowerPoint (`docx.read`, `xlsx.read`, `pptx.read`), is not counted as a file of the turn: a long file beside it may give its lines only.
- Beside another file, lines take the room of the notes too: half of the file's share, so fewer fit, and Jarvis says how many. The parts of a file wanted for its lines only count in the 256 KiB of the turn, so less of the next one may be read, which Jarvis says.
- The « at least » so many lines of a PDF cut at 256 KiB counts the title, the page marks and the blank lines its plugin writes.
- Asked for a summary and for lines in one request, the 9B model still left out the summary 1 time of 5; the lines were right.
- The model still copies the lines it writes in a file: long ones take as long as any answer.
- A file written or compared stays within 256 KiB: a longer one can be read, not rewritten.

## Sources

- Our own measures, with Qwen3.5-4B and Qwen3.5-9B on llama-server b13098.
- [`text-splitter` 0.33](https://docs.rs/text-splitter/0.33.6/text_splitter/): the crate not taken.
- Project specification, §6.3 (the context and what is kept of it).
