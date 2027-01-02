# HUD mockups

The reference for the HUD's look is the **validated mockup**: one page that runs offline, with every screen and state, in both themes. It is not versioned. `npm run compare -w jarvis-shell -- --mockup <folder>` measures the HUD against it, state by state ([setup](../setup.md#hud-comparison)). What the application has and the mockup does not is kept, in the common style.

## Historical boards

`mockups/` holds the six boards the HUD was first drawn from, 1440 × 900 each. They are historical: where they differ from the validated mockup, the validated mockup holds.

| File | Screens |
|---|---|
| `01-plein-ecran.png` | Full screen |
| `02-mode-reduit.png` | Orb (reduced mode) and its states |
| `03-reglages.png` | Settings |
| `04-premier-lancement-historique-mises-a-jour.png` | First run, history, updates |
| `05-popups-web-ecran-fichiers.png` | Web, screen and file popups |
| `06-popups-mail-office.png` | Mail and Office popups |

They come from the design document « Jarvis — Maquettes de l'interface » in Linear (project 03 · Interface HUD). The capture bench (`npm run screens`, [setup](../setup.md#hud-captures)) still shows some HUD screens beside them.

**Values, not structure.** The HUD takes a mockup's values (colours, sizes, spacing, durations, easing curves), never its markup. Those values live once, as CSS variables, in [`crates/jarvis-shell/src/lib/design/tokens.css`](../../crates/jarvis-shell/src/lib/design/tokens.css); components use the variables, never a literal. Text sizes, spacing and frames follow the validated mockup ([ADR-0247](../decisions/ADR-0247-hud.md)). In development, `?demo=tokens` shows them.

The boards' `.dc.html` sources are not in the repository: they load a script that is not provided, and are read as text only, never run ([setup](../setup.md#hud-mockups)).

The light theme is checked for contrast: each text colour at 4.5:1 at least on every surface (ENF-07), by `crates/jarvis-shell/src/lib/design/contrast.test.mjs`.
