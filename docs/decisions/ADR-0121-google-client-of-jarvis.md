# ADR-0121: A Google account is linked without a key, with a client Jarvis's maintainers register once

- Status: Proposed
- Date: 2026-12-22
- Ticket: JAR-420; the one click amended by JAR-580; `KnownFailure` removed by JAR-614
- Replaces, in [ADR-0104](ADR-0104-connection-catalogue.md): « A Google entry signs in with the user's client »

## Context

Google registers no OAuth client on its own, so ADR-0104 asked each user to create a Google Cloud project and give Jarvis its keys. Someone who is not a developer cannot do that, and the sign-in with those keys was never built: no Google account could be linked.

Three facts, checked on 2026-12-22, shape the answer:

- Google expects a desktop application to embed its client id and secret ([OAuth 2.0, installed applications](https://developers.google.com/identity/protocols/oauth2)), but « Developer credentials may not be embedded in open source projects » ([API terms](https://developers.google.com/terms)) and « You must never commit client credentials into publicly available code repositories » ([OAuth policies](https://developers.google.com/identity/protocols/oauth2/policies)).
- Google's MCP servers answer `initialize` and `tools/list` without a token. Waiting for a 401, Jarvis would show the account as connected without any sign-in.
- Google's servers publish every right they know, full access to the mails included. Asking what a server publishes would ask far too much.

## Decision

- **One Google client for Jarvis** (`CatalogueSignIn::ClientOfJarvis`), of type « Desktop app », registered once by the maintainers. The user chooses the service, reads what it opens, clicks « Se connecter », signs in to Google in the browser, and sees no key.
- **The client is compiled into the official builds only.** The release workflow gives `JARVIS_GOOGLE_CLIENT_ID` and `JARVIS_GOOGLE_CLIENT_SECRET` from the repository's secrets; the staging substitutes the public id into the `jarvis.google` manifest and the release build compiles the secret into `jarvis-plugins` as `JARVIS_OFFICIAL_OAUTH_CLIENTS`, applied only to the compiled client id and token address (JAR-728). They are never in the repository, a published manifest nor a log. A build without them compiles and works, and the `jarvis.google` plugin is left out of the bundle.
- **A server whose client is registered by hand is a `RegisteredServer`**: its origin, its client, the rights to ask, and what its sign-in page wants beyond OAuth. It is matched on the whole origin. Without kept tokens, `connect` asks for the sign-in and sends nothing.
- **Each server asks its own rights**, those Google lists for its tools. Agenda and Gmail are linked separately.
- **The sign-in asks `access_type=offline` and `prompt=consent`**: otherwise an account that signed in once may get no refresh token, and the user signs in again every hour.
- **Gmail tells the user beforehand that it requires a Gmail mailbox** (JAR-614, replacing `KnownFailure` from JAR-489). For an account made without a Gmail address, Google signs in, lists the tools, then answers « Gmail is not enabled for this Google Account » to every call. `KnownFailure` stayed unused by every other Google server (Drive, Docs, Sheets, Slides), so it is removed and the service chooser in « Fonctions » states « Il faut une boîte Gmail. » under Gmail before linking.
- **The catalogue is shown** under the field of « Ajouter une connexion ». A chosen server shows what it reads and changes before anything is added ([ADR-0103](ADR-0103-connections-in-functions.md)): a link in one click added the account before the user knew what it opened.

## Consequences

- `PROTOCOL_VERSION` is 51: `ConnectionFailure` has `client_missing`, `ClientRegistration` has `registered`, `CatalogueSignIn` has `client_of_jarvis` instead of `client_of_the_user`.
- Jarvis's Google project serves everyone. Google's 5,000 requests a day per product are shared by all users, and until Google verifies the project it accepts 100 accounts over its whole life, behind an « unverified app » page ([research](../research/connections.md)).
- The secret can be extracted from an installed Jarvis, as from any desktop application. It opens no account: a sign-in still needs the user, PKCE and the loopback address.
- The kept tokens leave out the response's `scope`, already in `granted_scopes`: Google's long rights, written twice, come close to the 1,280 characters the Windows Credential Manager takes.

## Not decided here

- Whether Google asks a paid security assessment for Gmail. Jarvis has no server, which is what the assessment is about, but Google lists no exception for a desktop application.
- What Jarvis does when the shared quota is used up.
