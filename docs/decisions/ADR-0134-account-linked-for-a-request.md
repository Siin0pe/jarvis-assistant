# ADR-0134: An account the request needs is offered on a card, and the request goes on once it is linked

- Status: Proposed; the re-asking verbs of point 8 superseded by [ADR-0193](ADR-0193-remove-follow-up-cues-and-relink-verbs.md)
- Date: 2026-12-24
- Ticket: JAR-479
- Extends [ADR-0105](ADR-0105-connection-proposed-by-the-model.md) to the accounts of the catalogue ([ADR-0104](ADR-0104-connection-catalogue.md)); its wait is extended to `connections.add` by [ADR-0178](ADR-0178-found-server-card-and-resume.md)

## Context

With no mailbox linked, « lis mes mails » gets « I cannot », or at best the advice to open « Fonctions ». The user then links the mailbox and asks again. The prompt already says that no account is linked (JAR-447), and one click links Google Agenda or Gmail ([ADR-0121](ADR-0121-google-client-of-jarvis.md)); nothing joins the two.

`plugins.enable` solves the same problem for a plugin that is off ([ADR-0099](ADR-0099-plugins-off-offered-by-the-model.md)): the prompt names it, a card asks, its tools join the turn.

## Decision

1. **`connections.link { account }` is a core tool** (`account_tool.rs`). `account` is `gmail`, `google_calendar`, `google_drive`, `google_sheets`, `google_docs` or `google_slides`, an id of the catalogue: the model gives no address, so the rule « the address comes from the user » does not apply. It is offered, and the accounts named in the system prompt, only while one of them is not connected and this build can sign in to it (`can_sign_in`).
2. **The card.** The gate asks every call, whatever the tool's permission, with no « toujours ». The card says « Lier ta boîte Gmail ? », what linking it gives, and that Google's page opens in the browser if Google asks for it: an account linked before, whose server did not answer, needs no new sign-in. Its buttons are « Lier ma boîte » (« Lier mon agenda », « Lier mon Drive », « Lier mes tableaux », « Lier mes documents », « Lier mes présentations ») and « Pas maintenant ». An account already linked reaches no card (`split_linked`).
3. **A spoken « oui » answers it**, unlike `connections.add`: the account comes from a fixed list, Jarvis says its name aloud, and nothing is linked until the user signs in on Google's own page. After a text from outside, the « oui » is a click, as for any step that leaves the computer ([ADR-0106](ADR-0106-spoken-yes-to-a-step-heard.md)).
4. **The turn waits for the sign-in, then goes on.** The 30 s of a tool call do not bound it: the time is the user's. The connector ends a sign-in left without an answer (`AUTHORIZATION_WAIT`, 10 minutes), and the turn stops waiting after 11 (`LINK_WAIT`), whatever became of the connection. « Stop » or another request ends the turn at once; the sign-in then goes on alone, the request is not taken up again, and the account serves the next one. Once the account is linked, its tools join the turn, as after `plugins.enable`, the system prompt is written again, since it named the account as not connected, and the model reads that it must go on with the request. An account linked from « Fonctions » while the turn runs joins it the same way, with no card.
5. **A connection already recorded is signed in again**, never added twice, and any attempt under way gives way to it: the silent one made at start opens no page, and the page of a sign-in left unanswered may be closed.
6. **A draft is said a draft.** The result tells the model so, and `MailWork` still corrects a draft said sent (JAR-489). The ticket was written when Gmail could only write drafts; since [ADR-0122](ADR-0122-mail-sent-after-a-card.md) Jarvis also sends, after its card.
7. **The wait is said on screen.** Once the sign-in page is open, a notice of the turn says that Jarvis waits for the sign-in and how to stop (`EngineEvent::ToolAwaitsUser`), until the call ends. It is never said aloud: the microphone could take its « stop » for the user's. The browser tells nobody that its page was closed, so closing it does not end the wait: « stop » does, and asking again opens the page again.
8. **« Pas maintenant » holds for the conversation** (`agent/run/declined.rs`). After it, a `connections.link` for that account reaches no card; the model reads that it must say the account is not linked and that the user can ask to link it. The card comes back when the request asks for it in words (« lie ma boîte mail », « oui »), or in a new conversation. The prompt does not change, so it costs nothing in the other requests.

## Consequences

- « Lis mes mails » with no mailbox takes one « oui » and one sign-in; the user does not repeat the request.
- The prompt and the tool take about 150 estimated tokens while an account is not linked, and nothing after. The longest prompt stays within its 2,500 tokens.
- The turn stays open during the sign-in, so for up to 10 minutes if the page is left open or closed. A reminder still shows meanwhile, and a sentence said without « Jarvis » outside a listening window is ignored, except « stop ». Inside a window (8 s after a wake, 20 s after he spoke), one heard as a request ends the turn, as in any turn.
- The HUD knows the card by `PermissionRequest.links`, the localized label of its button from the service's description (protocol version 97; the account stayed readable from the card's one call in version 94).
- The tool and the prompt's line are not measured on the tools bench against Qwen3.5-9B yet. The bench holds five requests for them.

## Alternatives considered

- **End the turn, then start it again once the account is linked.** The request would survive « stop » or a long sign-in, but Jarvis would start to talk and act alone, minutes later, on a request the user may have dropped.
- **Let the core spot a request about mails by its words, without the model.** It would not depend on the model, but « écris un modèle de mail » or « rappelle-moi d'envoyer un mail » would open the card too.
- **Wait less than the 10 minutes of a sign-in.** A closed page would hold the turn for less time, but a slow sign-in (a password to find, a second factor) would no longer take the request up again.
- **Say « not now » in the prompt instead of holding the call.** A small model may not follow it, and it would grow the prompt.

## Not decided here

- Outlook, which joins the list with its entry in the catalogue (JAR-476).
