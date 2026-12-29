# ADR-0132: The core writes a receipt after each action, whatever the answer says

- Status: Proposed
- Date: 2026-12-24
- Ticket: JAR-518
- Completes: [ADR-0082](ADR-0082-summaries-and-plugin-notices-in-each-language.md) (the texts a plugin shows, in each language), [ADR-0010](ADR-0010-announce-steps-and-validation-levels.md) (the steps announced)

## Context

What Jarvis did was told by the model's own words. A small model says « c'est fait » when nothing ran, or says nothing of what did. The checks on the answer's claims catch part of it, after the fact, and only in what they recognise. The user needs a proof that does not come from the model.

The core already knows what ran: the call the gate reviewed, its arguments, and the result's `outcome`.

## Decision

1. **A receipt per action that changes something**, written by the core from the call and its outcome, in `ToolResult.receipt`. A tool whose access is a reading has none, so an answer without action shows none. Several actions give one receipt each, in their order.
2. **Its words come from the manifest**: `receipt = { en, fr }` in the tool's policy, a template filled like `summary` (« Rappel créé : « appeler le garage » »). An object the call names by its id alone is named by what the turn last listed, as on the card (« Rappel annulé : « appeler le garage » »). It is refused on a tool that changes nothing (`ReceiptWithoutChange`), and its placeholders are checked like a summary's (`BadReceipt`). The core's own tools word theirs in `permissions/assess/policy.rs`, `settings_tool/wording.rs` and `connections_tool.rs`. A setting's says the value it has (« Réglage en place, thème : sombre »), which holds when it already had it, « Réglage demandé » for the model, which changes once the answer ends, and « Affichage demandé : l'orbe » for a view it opens instead (ADR-0136).
3. **Only an outcome `done` says that it was done.** A refused or failed call carries the step's summary, and the HUD marks it « ✕ … , refusé » or « ✕ … , échec » (« ✕ Refusé : … » or « ✕ Échec : … » on the full screen's card, which cuts a long text). A tool that did not answer within its time may have acted: the word is « échec », never « non effectué ».
   A failure shows under the answer once the turn has ended, and not when a later call of the same tool, with the same summary, succeeded: a plugin tells the model of its own mistake (a wrong date) and the model calls again, so the action went well. A summary that names no object is not compared, since the later call may be another action. The history keeps both.
   A core tool that did nothing fails: `memory.remember` with the memory off is an error, not a success.
4. **A changing tool without a receipt** says « Fait : » and its summary, else its label, else « Une action ». Never its identifier. Every tool of a connection is a change for the gate, which trusts no word of its server. The tools of the catalogue's servers are known by name (`connections/words.rs`): each change has its words (« Brouillon créé », « Événement créé »), and a lookup has no receipt. A tool of any other server always has one, « Fait : Une action en ligne », whatever its name says: a receipt too many is better than a change that shows nothing. A mail sent says to whom, copies included, from a server of the catalogue or from the mail plugin (« Mail envoyé à paul@example.com »); an unknown server's tool with a `to` is not called a mail. An account linked says which one (« Compte lié : Gmail »).
5. **The model does not read it**, and the plugin's server cannot write it: the gate sets the field after the tool's answer.
6. **It is shown, not spoken.** It sits under the answer as soon as the result comes (a failure, once the turn has ended), before the first word if the answer has none yet, in the whole answer's panel, and in the history in place of the summary. On the full screen, the last one also fills a large card over the central core, with what was asked and the name of the plugin or the account that acted; the card shows « En cours » while an action announced as a change runs, and no end without a receipt (JAR-531). Speaking it would delay or repeat the answer; the checks on what Jarvis says stay as they are.

## Consequences

- `PROTOCOL_VERSION` is 79. The field is optional: a turn recorded before it reads as it was, and shows its summaries as before, so the database needs no migration.
- The tests read every shipped manifest: a tool that changes something without a receipt in both languages fails (`tests/it/plugins.rs` of `jarvis-protocol`).
- A file is shown by its name, never by its whole path, whether the step was done or not; a move shows each file with its folder.
- The box under the answer keeps two lines for the receipts: past two, the last one and how many others, with how many of those were not done. In a short window, whose box holds two lines of answer, they keep one line: past one receipt, how many. A long one is cut in the box, its mark kept: the box opens the panel, even before the answer has a word. The whole answer's panel and the history show them all, whole.
- A step's summary may leave out what tells two actions on one object apart: a window's place, a cell of a workbook, a slide, the files renamed in a folder. « Mets Word sur l'autre écran, puis réduis-le » shows only the success under the answer when the first placement failed. The history shows the two.
- The full screen's card (`fullscreen/action/`) reads what this decision already sends: no field was added. « En cours » comes from the plan (`PlannedCall.readOnly`), where any tool of a connection is a change: a lookup of an account shows its card while it runs, then none of its own, as a lookup has no receipt. A turn stopped during an action takes the card away: nothing says how the action ended. The card never goes back to an earlier action's « ✓ » once a later one stopped or failed, since it would read as that one's.
- The reduced window's reply box (`reduced/Reply.svelte`) and the recent exchanges (`fullscreen/exchanges/RecentExchanges.svelte`) show no receipt: they are in the full screen and in the history.
- A lookup of a server outside the catalogue says « Fait : Une action en ligne ». A tool Google adds or renames does too, until `connections/words.rs` names it: a line of the log names it each time its server connects.
- Jarvis's sentence before a change of Gmail or Google Agenda names it (« créer un brouillon ») instead of « utiliser un outil ».
- Those tools now have a label, but an announcement past 200 characters never shortens an online step to it, nor a mail the mail plugin sends (ADR-0106, point 3): it still says who gets the mail, so a spoken « oui » does not send it to someone the user did not hear.
- A plugin turned off while its card is open still has its receipt: the gate keeps the words of a plugin turned off, for receipts alone.
- A mail whose server did not confirm it may have left (ADR-0162, point 5): its receipt says « échec », and the plugin tells the model that it may have been sent.
- A turn a new request interrupts keeps the receipts it already had. An action still running then has none, as its late result is ignored (ADR-0165), though it may finish: the history says « interrompu », never that it was done.
- A call that ran over its time, then succeeded when called again, shows only the success under the answer, though the first one may have acted. The history shows the two.
- An application is « Ouverture demandée » by the name the user gave: the system plugin may match another name.
- `files.write` with the content the file already has succeeds, so it says « Fichier écrit ».
- A reminder the turn never listed, or cancelled from its own window, has no name to show: its receipt says « Rappel annulé » alone.

## Sources

- JAR-518.
- `jarvis_protocol::tool::ToolResult`, `jarvis_core::permissions::receipt`, `crates/jarvis-core/tests/it/receipts.rs`.
