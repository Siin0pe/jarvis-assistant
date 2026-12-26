# HUD mockups

`mockups/` holds the six reference boards of the HUD, 1440 × 900 each:

| File | Screens |
|---|---|
| `01-plein-ecran.png` | Full screen |
| `02-mode-reduit.png` | Orb (reduced mode) and its states |
| `03-reglages.png` | Settings |
| `04-premier-lancement-historique-mises-a-jour.png` | First run, history, updates |
| `05-popups-web-ecran-fichiers.png` | Web, screen and file popups |
| `06-popups-mail-office.png` | Mail and Office popups |

They come from the design document « Jarvis — Maquettes de l'interface » in Linear (project 03 · Interface HUD), which also holds the visual system and the animated canvas. The capture bench (`npm run screens`, [setup](../setup.md#hud-captures)) compares the HUD with them side by side.

**Values, not structure.** The mockups were drawn as HTML and CSS boards (`*.dc.html`). The HUD takes their values (colors, sizes, spacing, durations, easing curves), never their markup. Those values live once, as CSS variables, in [`crates/jarvis-shell/src/lib/design/tokens.css`](../../crates/jarvis-shell/src/lib/design/tokens.css); components use the variables, never a literal. Text sizes, spacing, frames and panel grounds are a shorter set than the mockups' ([ADR-0162](../decisions/ADR-0162-hud-visual-signature.md)). In development, `?demo=tokens` shows them.

The `.dc.html` sources are not in the repository: they load a script that is not provided, and are read as text only, never run. Anyone reading a value finds them in the folder named by `JARVIS_MOCKUPS_DIR` ([setup](../setup.md#hud-mockups)).

The mockups have no light theme: the light values of `tokens.css` are a proposal (JAR-132), each text color at a contrast of 4.5:1 at least on every surface (ENF-07), checked by `crates/jarvis-shell/src/lib/design/contrast.test.mjs`.
