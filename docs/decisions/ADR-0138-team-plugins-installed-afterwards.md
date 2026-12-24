# ADR-0138: The team's plugins may be installed afterwards, from a signed list

- Status: Proposed
- Date: 2026-12-24
- Tickets: JAR-536, JAR-563 (parent JAR-556)
- Amends: [ADR-0004](ADR-0004-built-in-plugins-as-mcp-servers.md) (« No plugin is installed at runtime »), [ADR-0060](ADR-0060-where-the-builds-plugins-are-read.md) (decisions 1 to 3), [ADR-0077](ADR-0077-plugins-shipped-and-installation-guarded.md) (decisions 1 and 3)

## Context

A plugin reaches the user only with a new version of Jarvis. The maintainer agreed on 2026-12-24 that plugins may be installed separately. A plugin runs with the user's rights and nothing isolates it: its guarantee is the team's review.

## Decision

1. **Only the team publishes.** A plugin that can be installed is one of this repository, reviewed like the shipped ones, built and signed by this repository's workflow. No sandbox is added while this holds; another author's plugin needs isolation first and its own ADR.
2. **One signature, on the list.** `plugins.json` names, for each plugin, its identifier, version, `api`, rights, and for each system the package's address, size and SHA-256; it lists the withdrawn versions and carries a number that only goes up. The key is the one that signs Jarvis's updates (ADR-0066): no new secret. A package is trusted only through the list.
3. **A published version is never replaced.** A plugin whose folder changed raises its version, and keeps its folder and its identifier together, which name its packages. The list names the commit it is made from, and the next one is made from a commit that contains it. A withdrawn version stays withdrawn. A plugin no longer offered stays in the list as `retired`, which the application ignores.
4. **The list and the packages sit on the fixed `plugins` GitHub Release**, a prerelease, so it is never « latest » and the application's update files do not move (ADR-0066).
5. **Which plugins are listed** is `SHIPPED` and `OFFERED` of `.github/scripts/plugins-bundle/shipped.mjs`; every other folder of `plugins/` is held back with its reason.
6. **Installation** (planned, JAR-564 and JAR-565): each installed version has its own folder, with its manifest and program, under the data folder, which the permission gate already refuses; its name is not `plugins`, which on Windows may be the installation's. A server's program runs only from its own version's folder. A release reads the shipped plugins and these, an installed newer version replacing a shipped one; removing it gives the shipped one back. Nothing is downloaded without the user's consent to the rights shown, which the core checks against the package's manifest; no tool of the model installs. A list older than one already accepted is refused. A change takes effect at the next start, and a version that fails three times gives back the previous one.

## Consequences

- A fix to a plugin no longer waits for a version of Jarvis.
- The update key now protects the plugins too: losing control of it loses both.
- Withdrawing works only for what reads the list: a copy that is offline keeps the version.
- Only published builds embed the public key: elsewhere installation is unavailable.
- Each publication is a tag and an approval, apart from the application's.

## Considered and rejected

- **Signing each package**: nothing could then withdraw a version or refuse an older one.
- **Installing into the application's folder**: the Windows installer empties `plugins/` at each update (ADR-0077).
- **Waiting for isolation (JAR-538)**: it guards against unreviewed code, of which there is none here.
- **Comparing the built programs to tell whether a plugin changed**: two builds of one source differ; the folder's digest is compared.

## Sources

- [Minisign](https://jedisct1.github.io/minisign/): the signature format.
- [GitHub: linking to releases](https://docs.github.com/en/repositories/releasing-projects-on-github/linking-to-releases): the latest release is never a prerelease.
