# ADR-0103: The connections in « Fonctions », added from a window that reads the server first, their tools asking by default

- Status: Proposed
- Date: 2026-12-14
- Ticket: JAR-393; the window that adds one amended by JAR-580, JAR-581 and JAR-582
- Completes: [ADR-0102](ADR-0102-connections.md), whose commands and events this page drives.

## Context

A connection (ADR-0102) is added, connected, signed out and removed by commands, and its state follows by events. The user needs one place to do it, the place where the plugins' tools are already set (« Fonctions », ADR-0084), and needs to see what a server is before Jarvis records it and opens a sign-in page.

The core trusts nothing a connection's server says of its tools (ADR-0102, « Tools »): none is read-only. A tool with no reason to confirm runs at « Toujours » by default (ADR-0084), so a connection's tools would act on the user's account online, sending a mail or creating an event, without a card until the user set them.

## Decision

- **One list.** « Fonctions » lists the connections of `connection.list` after the plugins, each line starting « Connexion », with its state. The HUD's store keeps each connection's last `connection.state` (`HudState.connections`), `null` once `connection.removed` arrived, so the page follows a connection the model or another window changed. A connected connection counts as on in the count.
- **A connection's page.** It shows the name, the publisher, the address and the state, and offers what the state allows: « Se connecter », « Réessayer » after a failure, « Annuler » while the sign-in page is open or the server is being reached (`connection.disconnect`), « Se reconnecter » (`connection.disconnect`, then `connection.connect`: a new sign-in, another account possible) and « Se déconnecter » once connected, and « Retirer », which asks first. Connected, its tools are set « Toujours », « Demander » or « Jamais » as a plugin's, with the same `permission.update`.
- **The window that adds one.** « Ajouter une connexion » opens a modal window with one field, for a known service's name or a server's address. A name filters the catalogue; a name it does not hold is searched for (below). An address is sent only when the core can read it as a `ConnectionUrl` (https, or http on the loopback, no credentials, no fragment), and `connection.inspect` reads it. **The rights show before anything is recorded**, for a known service what it reads and what it changes (`connection.catalogue`), for an address its sign-in service (the authorization server's host, or no sign-in), the rights asked when the server gives them, and a name (the host by default, at most 80 characters, the user may change it). No publisher is asked: a user who has only an address does not know one. A server Jarvis cannot register with stops there.
- **Searching by name.** Enter on a name the list does not hold sends `connection.search` (ADR-0140). « Arrêter », an edit of the field or closing the window sends `connection.search_cancel`, and an answer that arrives later shows nothing. Several servers, three at most, are a list chosen like the catalogue's. The server chosen is read with `connection.inspect` before it is shown, so the window says truly whether an account is asked: its address, where it was found, the account, and whether it is the service's own. Another one carries a warning and « Continuer quand même », which Enter in the field does not press; it is never called the user's account with the service: the window says the host that signs in, the rights asked, and names the publishing domain while the browser is open. Its rights follow, under the name typed, with the domain that publishes it as publisher (the registry checked it; none when the user gave the address). No server found and a registry that cannot be read are two screens, neither giving an address.
- **Connecting.** « Se connecter » is `connection.add` then `connection.connect`, and the window follows the connection's state. While the browser signs in, « Annuler » and Escape send `connection.disconnect`, so the wait really stops, and « Rouvrir la page » sends `connection.disconnect` then `connection.connect`, no failure shown in between. « Réessayer » after a failure only connects. Each `ConnectionFailure` says what to do.
- **Connected.** The window says « C'est prêt » and that permissions are set in « Fonctions ». A service of the catalogue, recognised by the connection's address, offers a request to try: a text of the HUD, one per `CatalogueId`, so that a service without one does not compile. The core's catalogue holds no sentence of the interface. « Essayer » sends it with `turn.submit`, then shows the conversation; a refused request stays in the window with its reason. A server added by its address has no example, only « Terminer ».
- **Already added** is seen by the address before anything is sent, and leads to the connection's page. A connection added since the page read `connection.list` is refused by the core (`connection_exists`), which leads to the same screen.
- **A connection's tool asks by default.** `PermissionReason::OnlineService` is the reason of every tool of a connection: the gate asks it by default, and the user may set it to « Toujours » or « Jamais » like any other. `ConnectionTool` carries that reason (`confirm`), so the page shows the default the gate holds instead of a copy of the core's rule.
- The catalogue of known servers (ADR-0104) gives the window its known services; it is not decided here.

## Consequences

- `PROTOCOL_VERSION` is 47.
- The account a connection is signed in to is not shown: the protocol carries no account, and reading one asks the OpenID `id_token` Jarvis does not keep (ADR-0102, « The tokens »).

## Sources

- MCP specification 2025-11-25, « Authorization »: https://modelcontextprotocol.io/specification/2025-11-25/basic/authorization
- RFC 9728, OAuth 2.0 Protected Resource Metadata: https://www.rfc-editor.org/rfc/rfc9728
