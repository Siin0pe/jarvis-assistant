# ADR-0192: An answer always stands, and what no tool did is said after it

- Status: Proposed
- Date: 2026-12-29
- Tickets: JAR-716, JAR-635
- Amends: point 6 of [ADR-0147](ADR-0147-open-windows.md) (how a step announced after a reading is recognised, and what Jarvis then says), what [ADR-0126](ADR-0126-attached-files.md) says of claims beside a file, and the six phrases of [ADR-0158](ADR-0158-music-through-the-systems-media-controls.md)

## Context

The model sometimes says « je l'annule » and calls nothing. Such an answer is asked again once, which calls the forgotten tool: 98 % of S1's tools bench right against 92 % without it (`claims.rs`). When the second try called nothing either, « Je ne l'ai pas encore fait. » took the place of the answer.

Two lists per language held whole phrases, one for each tense, pronoun and adverb met. They missed « je l'annule maintenant » and « je viens de supprimer », and took « Bonjour Paul, j'annule la réunion » for a claim: the message the user had dictated was lost.

On 28 December 2026 the developer decided to rest on the typed fact, a tool called or not, a mail sent, drafted or nothing.

That fact alone does not tell the two apart: no tool runs for « je l'annule », nor for a message to Paul. Asking the model to judge its own answer was measured and refused (below). So the words are still read, but they no longer decide what the user loses.

## Decision

1. **The fact comes first.** `claims::Done` says what the turn did before the answer: nothing, files the core opened, or tools that only read. `Changed` says what its calls changed: once one that changes something succeeded, no answer is judged, even when a rule refused another step after it. A mail said sent is still compared with what the tools did for mails (`MailWork`).
2. **No line ever takes an answer's place.** When no tool did what the answer claims, one line follows it, shown and spoken: « En fait, rien n'a été fait pour l'instant. » / “Actually, nothing has been done yet.” A first answer that claims is still held and asked again unseen: the second one is said in its place, or the first if the second writes nothing and calls nothing. A change already heard (« c'est fait », not « je regarde ») is followed by the line even when the second try reads something; after a tool that only read, a change counts only when « je » made it (« je l'annule », not « le fichier a été modifié lundi »). With the thinking mode on, nothing is asked again, and the line is said too. Some texts stay unsaid, as before: what the model says after the user's « non », a claim at the second try of an awaited answer ([ADR-0155](ADR-0155-answer-awaited-by-a-plugin.md)), and a first answer whose second try fails or is cut by the length limit before any word.
3. **Verbs and a little grammar** (`claims/own.rs`), in place of the lists of phrases: « je » where a clause opens, the few words that may stand between, then a verb of Jarvis's, listed once for every tense (`claims/fr.rs`, `claims/en.rs`). After « je vais » any verb counts, but those the answer itself does (« expliquer »); after « laisse-moi » or « j'essaie », only once a tool has read. The verbs are sorted by what they do, since a tool that only read cannot have changed anything. A quotation, what follows a colon, a question, advice (« je remplacerais ») and an offer (« si tu veux, je l'annule ») claim nothing.
4. **A request for words is not a request for an action.** When the user asks only to write, translate or correct something, with no other step and nothing of the computer's to read or write in, « je » may be someone else's: only « c'est fait », a draft, and « j'ai corrigé ton texte » with no text given, still count.
5. **The tools bench judges with the core's own rules** (`examples/claims.rs`), no longer with copies.

## Consequences

- The word lists of the claim rules go from 333 entries of several words to 113; those of one word go from 287 to 445, since each says one thing (a verb, a determiner, a place).
- A false « c'est fait » is heard, then denied, where it was hidden before.
- An action said without one of the verbs (« Voilà, le volume est à 30 % ») is still missed. A new verb is one word, for every tense.
- « Écris à Paul que mon écran est cassé » names the screen, so « je change d'écran » in its message may be followed by the line.
- An offer is read from what the user is to do: anywhere before the step (« donne-moi l'heure et je le crée »), and after it only « si tu veux » with no comma before it, and a few words such as « dès que tu confirmes ». « Je te rappelle d'appeler Paul quand tu rentreras » is a claim; « quand tu rentreras, je te rappelle d'appeler Paul » is taken for an offer, and missed.
- « Tu peux me donner l'heure, et je le crée » is taken for a claim: the line after it is true, but not needed.
- After a tool that only read, « c'est fait » and « le rappel a été supprimé » are still taken for what it read, as before.
- A message asked for in other words (« plus court ») may be asked again, and the second text said in its place; a turn of phrase with one of the verbs (« je me range à ton avis ») may be followed by the line.
- After a file the core opened, « j'ai ouvert le navigateur » is taken for true, as « j'ai ouvert le document » is.
- To measure with the real model, on the tools bench: that the second try still brings what it did.

## Rejected

- **The model judging its own answer**, which needs no list: on written cases, Qwen3.5-9B `Q4_K_M` was right 5 to 7 times of 10 depending on the wording of the question, and one wording always answered « non » ([core-and-model.md](../research/core-and-model.md)).
- **A second try after every answer with no call**, which needs no list either: it called the right tool for 11 of 18 false claims, but asked again for a message to Paul it went to read the user's selection ([core-and-model.md](../research/core-and-model.md)).
- **The line on every answer with no action**: it would follow « Canberra ».

## Sources

- JAR-716, JAR-635, JAR-618.
- [core-and-model.md](../research/core-and-model.md): what the former rules missed and flagged, and the two ideas measured here.
