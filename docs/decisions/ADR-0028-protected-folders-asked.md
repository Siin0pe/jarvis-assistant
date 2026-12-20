# ADR-0028: Protected folders are asked; Jarvis's data folder and the user's forbidden folders are refused

- Status: Accepted; point 6 superseded by [ADR-0084](ADR-0084-tool-permission-set-by-the-user.md): « always allow » covers the whole tool, a system command included
- Date: 2026-12-06
- Tickets: JAR-122
- Supersedes: in [ADR-0007](ADR-0007-permission-gate-and-tool-inputs.md), « a path inside a protected folder is refused » (point 1) and « the protected-folder refusal is never bypassable »; in [ADR-0010](ADR-0010-announce-steps-and-validation-levels.md), « protected folders are refused at every level » (point 4); in [ADR-0024](ADR-0024-permission-gate.md), the refusal of point 1, its comparison of a path with a protected folder by `unicase`, and the two open questions of its consequences

## Context

ADR-0007 refused any path in a protected folder, with no way around it. In use, that refusal blocks what the user asks for on purpose (« modifie mon fichier hosts », « lis ma configuration SSH »): Jarvis cannot do it, and the only way out was to edit the list by hand. A request the user makes is now asked, not refused, and lasting access is the user's to give in the settings.

Asking is not refusing, and the risk the refusal guarded against stays: the model also reads text the user did not write (a mail, a web page, a file), and such a text can steer it toward a protected file (prompt injection). OWASP's « Excessive Agency » (LLM06:2025) names the defense: a person approves each high-impact action, and authorization is enforced outside the model. Two places therefore stay out of reach of a single « oui »: the access is granted for this call only, and Jarvis's own data folder, which holds its permissions, is never reachable from a conversation, or one obtained « oui » could rewrite them.

ADR-0024 left two questions for the specification, answered the same day with the proposals of that ADR: the protected folders of Linux and macOS, and what « always allow » keeps for a mail or a system command.

## Decision

1. **A path in a protected folder is asked, every time** (`PermissionReason::ProtectedFolder`): the call needs validation in every `ValidationMode`, `off` included, and a rule that allows it does not skip the question. A rule that denies it still refuses it. The card says that the path is in a protected folder; the HUD shows « Jarvis veut accéder à … (dossier protégé). Autorisez-vous l'accès ? » (JAR-17).
2. **The answer is for this access only.** A card has no « always » for such a call: `always_allow` adds no rule for it, even when the user answers « toujours » for the other calls of the card. Lasting access is given in the settings, outside the conversation, by taking the folder off `protected_folders`.
3. **Jarvis's data folder is refused, with no way around it**: `permissions.toml`, `config.toml`, `jarvis.db` and the models. It is not in the editable list; the gate checks it apart (`Folders::data`), before the protected folders and the rules.
4. **The folders the user forbids are refused, with no question** (`PermissionSettings::forbidden_folders`, empty by default): whatever the rules, the validation mode and the answer. The user fills the list in the settings; a forbidden folder inside a protected one stays refused. Order: the data folder, the forbidden folders (refused), the protected folders (asked). A `permissions.toml` saved before has no such key and reads as empty (`jarvis-storage`, not `#[serde(default)]` on the protocol type).
5. **Default lists** (`crates/jarvis-shell/src-tauri/src/system_paths.rs`, when `permissions.toml` does not exist yet):
   - Windows: unchanged (ADR-0024 point 8), and the user's `.ssh`.
   - Linux: `/etc`, `/boot`, `/usr`, `/bin`, `/sbin`, `/lib`, `/var/lib`, `/root`, and the user's `~/.ssh` and `~/.gnupg`. These are the Filesystem Hierarchy Standard's host configuration, boot files, programs and libraries, and variable state; `/bin`, `/sbin` and `/lib` are often links into `/usr`, resolved by the gate.
   - macOS: `/System`, `/Library`, `/usr`, `/bin`, `/sbin`, `/private/etc` (`/etc` is a link to it), and the user's `~/Library/Keychains`, `~/.ssh` and `~/.gnupg`. Apple's System Integrity Protection guards `/System`, `/usr`, `/bin`, `/sbin` and `/var`; `/var` is left out, as it holds every program's temporary files (`/var/folders`) and would ask for each.
6. **« Always allow » on a tool that confirms keeps the argument its manifest names** (`ToolPolicy::always_allow_by`, a JSON pointer to a string): `/to` for a mail allows that recipient only. Without it, the first path argument, else the `confirmWhen` argument, as before. **A system command is never allowed for good**, whatever its manifest says: each one is asked.
7. **A path is compared with a folder name by name, by the Unicode canonical caseless match** (`caseless`, case folding and NFD, Unicode §3.13), in place of `unicase`'s case folding: macOS takes « é » written as one character (NFC) or as « e » and a combining accent (NFD) for the same name, and `unicase` told them apart, so a folder named with an accent could be reached under the other spelling. Each folder's names are folded once, `NFD(casefold(NFD(name)))`, when the settings change (`FolderKey`), and a call folds its own path once: the same comparison as the library's `canonical_caseless_match_str`, checked by a test, without redoing it per folder. Case is still ignored, as for JAR-8. A `deny` rule compares the path and its pattern in NFC (`unicode-normalization`), case ignored as before; an `allow` rule keeps both as written, so a spelling it does not match is asked, never allowed. `strict-path`, the boundary crate of `soft-canonicalize`'s author, was read and set aside: it compares with `Path::starts_with`, case-sensitive, which is safe for a jail (a wrong case is refused) and unsafe for a list of folders to protect (a wrong case escapes).

## Consequences

- The gate never refuses a protected folder by itself any more: a refusal comes from the data folder, a folder the user forbids, a rule, a path it could not check, or the user's answer.
- `PermissionReason` has a fifth value, `ToolPolicy` a new optional field and `PermissionSettings` a new list: the TypeScript bindings change; a manifest without `alwaysAllowBy` keeps its behaviour.
- The HUD's card (JAR-17) hides « toujours » when one of its calls is in a protected folder, and the settings screen lets the user take a folder off the protected list or add one to the forbidden list.
- AGENTS.md's rule on protected folders says « asked, every time; the data folder refused ».

## Sources

- [OWASP Top 10 for LLM Applications, LLM06:2025 Excessive Agency](https://genai.owasp.org/llmrisk/llm062025-excessive-agency/): human approval of high-impact actions, authorization outside the model.
- [Filesystem Hierarchy Standard 3.0](https://refspecs.linuxfoundation.org/FHS_3.0/fhs/index.html): `/etc`, `/boot`, `/usr`, `/var/lib`, `/root`.
- [Apple, About System Integrity Protection on your Mac](https://support.apple.com/102149): `/System`, `/usr`, `/bin`, `/sbin`, `/var`.
- [Unicode Standard, §3.13 Default Case Algorithms](https://www.unicode.org/versions/latest/core-spec/chapter-3/#G34145): canonical caseless match, `NFD(toCasefold(NFD(X)))`; implemented by [caseless](https://docs.rs/caseless/0.2.2/caseless/) (unicode-rs).
- [strict-path 0.2.3 source](https://docs.rs/crate/strict-path/0.2.3/source/src/validator/path_history.rs): its boundary check is `Path::starts_with`.
- [ADR-0007](ADR-0007-permission-gate-and-tool-inputs.md), [ADR-0010](ADR-0010-announce-steps-and-validation-levels.md), [ADR-0024](ADR-0024-permission-gate.md).
