# AGENTS.md: crates/jarvis-shell/src/

Rules for the HUD (Svelte 5, TypeScript): its screens and words, the store that follows the core, Svelte 5 and the DOM, layout, style and accessibility, animation, and the front tests and captures. The root [AGENTS.md](../../../AGENTS.md), the shell's [common rules](../AGENTS.md) and the theme files of [docs/rules/](../../../docs/rules/) apply as well.

## Tauri and HUD rules

- The HUD only displays: state comes from core events, actions go back as commands. No business logic in Svelte ([ADR-0005](../../../docs/decisions/ADR-0005-hud-svelte-vite.md)).
- Svelte 5 runes (`$state`, `$derived`, `$effect`); TypeScript strict; import protocol types from `src/lib/protocol/`, never redeclare them.
- Accessibility (ENF-07): real `<button>` / `<a href>` / labelled `<input>`, everything reachable with the keyboard, text contrast ≥ 4.5:1, `prefers-reduced-motion` respected.
- **A sentence says what to do or what the user needs to know.** Plain and short, no exclamation mark, code, id or core reason. Texts are Fluent messages (`lib/texts/`), French in « tu » (`texts.test.ts`). A privacy line says only what left the computer; else `null`, with no line. Setting and list lines use `ui/Row.svelte`, `help` optional.
- **One voice and one vocabulary, in the HUD and in the core's notices.** The core speaks of itself as « je »; a HUD screen names it « Jarvis ». An error has a subject and a verb (« Jarvis n'a pas pu lire les voix »), and an unsaved choice says what happens at next start. Words: « modèle » (not profil), « fonction » (not plugin), « message » (not notice), « e-mail », « mémoire vidéo », « jetons/s ». Keys match the keyboard (« Ctrl + Maj + S »); apostrophes are straight.

## HUD behaviour rules

### Words and screens

- **One module names a key for every screen**: `src/lib/keys.ts` (`keyLabels`, `SUPER_KEY_NAMES`) names a shortcut's keys and each system's Super key, from what `src/lib/platform.ts` reads (`currentKeySystem`). Shared vocabulary is a leaf both import.
- **What a card shows is read by the user**: a setting's name and its value with a unit, never the internal key (« followUpMs : 200000 »).
- **A frame that offers navigation owes the way out of its last step**: the journey's last step has a primary « Terminer » that sends `onboarding.finish`, writing `"done"`.
- **A screen two places show is one component, never a copy**: the download's rows, bar, pause, resume and failed-row retry live once in `ModelProgress.svelte`, drawn by the journey and « Réglages, Modèle ».
- **A bar glows only while the thing it measures moves, and a button promises only what its command does**: the download bar is still outside the `running` phase; `models.download` resumes every model not installed, so its « Réessayer » sits under the list, not under one row with a label naming that row, and shows only once the run ended, since the core ignores the command while one goes on.

### The HUD follows the core

- **A setting the core publishes only for the HUD is read by the HUD**: `reducedMotion` reaches every snapshot and `settings.changed`; `src/lib/still.ts` composes it with `prefersReducedMotion.current`, and every screen that animates reads that (ENF-07).
- **When the HUD cannot tell what an event did, the field goes to the core, not a copy of its rule to the HUD**: a `tool.result` carries its own `outcome`, and the store guesses nothing from the plan or the card. A field of a type the history stores changes with a migration of `jarvis.db` and a new `PROTOCOL_VERSION`, or every stored conversation that holds the old shape fails to open; one the core empties and omits when empty (`ToolResult.names`) needs neither, read as its default.
- **Derive a HUD state from the order the core sends, read in the core's code, never from a fixture or from each event alone**: the core publishes `turn.ended` then `speech.state` off after the last sound or a card's question, so `orbState` reads a turn whose voice stopped as answered and the orb never flashes « thinking ». A fact about one turn goes on it in the store (`TurnView.activity`), not a comparison of global timestamps. Replay a stream and assert the state sequence (`orb_cycle`).
- **A screen that changes the settings reads them again after each change it made**: every `settings.update` and `shortcut.set` raises the revision, and the core refuses a change sent at a revision it replaced, so a screen that keeps the revision it first read gets every second change refused as a conflict.
- **Follow a one-off event kept as a last value by the object, never by its millisecond**: two `ui.show` of one step share their millisecond, and a check on the time drops the second.
- **End a wait on an outcome the core reports both ways**: a failed profile switch sends no `profile.changed`, only `model.health` back to `ready` and a notice. The feed applies a batch of events before any `$effect` runs, and a snapshot replaces those lost, so a wait on a passing state (`starting`) compares a count the store keeps (`HudState.modelRestarts`), never what an effect saw.
- **A TypeScript view model is derived from the generated protocol type, never declared again beside it**: the view model is a `Pick` of, or an intersection with, the generated type (as `screens/journey-voice.ts` does with `VoiceInfo`).

### Svelte 5 and the DOM

- **Never name a Svelte prop or local `state`** in a component that uses the `$state` rune: Svelte 5 then reads `$state` as the auto-subscription of a store called `state`, and mounting fails with `store_invalid_shape`. The screens take the HUD's state as `hud`.
- **Read a prop a component copies into `$state` through `untrack`, and a prop whose first non-null value starts a load inside an `$effect`, never by an `if` at the top level**: Svelte 5 warns `state_referenced_locally` for both, and the top-level `if` sees only the first value.
- **Draw a control that follows the core from a writable `$derived` of the core's value, never from a `$bindable` prop passed one way**: `Switch` binds its input's `checked`, so a parent giving `checked={x}` without `bind:` lets a click keep the switch moved while `x` stays put. `ui/CoreSwitch.svelte` binds `let shown = $derived(checked)` and puts it back in its `onchange`.
- **Read a `<select>`'s value from its own `change` event when a handler acts on it**: with `bind:value` and an `onchange` on the same element, the handler may run before the binding updates the state; read `event.currentTarget.value`.
- **Never act on a radio group's `change` when an arrow key caused it**: the arrows move the focus and check each radio on the way, so acting on `change` sends a command at every key. Arrows move the choice; Enter or a button applies it; a click applies at once.
- **A control that reads the keyboard focuses itself**: WebKit (macOS) does not focus a button on a click. While it records keys it swallows every key, also while its keys are being sent, or Escape leaves the screen.
- **Write a run of inline parts on one template line in Svelte**: a newline between `{#if}` blocks inside a `<p>` renders as a space.
- **A dialog that relies on its native `cancel` event stops the `keydown` of Escape, without preventing its default**: `MainWindow` hears every key of the window; a dialog that acts on the `keydown` itself prevents the default instead, which `MainWindow` skips (`ConnectionDialog.svelte`, `popups/PopupFrame.svelte`).
- **A modal dialog leaves everything outside it inert, the approval card included**: the card calls `cardArrives` (`popups/card-waits.ts`) before it takes the focus, and each centred `PopupFrame` is non-modal until the card leaves (`joinFrames`).
- **Close a dialog before its node leaves the page, then give the focus back yourself**: a `<dialog>` removed while open loses focus to `<body>`.

### Layout, style and accessibility

- **Mark a pending action with `aria-disabled` and its label, never `aria-busy` on a button**: the capture bench waits for every `aria-busy="true"` to clear; `disabled` on the button just pressed throws its focus to `<body>`. `aria-disabled` stops nothing: the handler refuses the second press (`ui/RadioCard.svelte`).
- **Never clip a focusable control with `clip-path` or `mask`**: they cut the focus outline too (WCAG 2.4.7); draw the chamfer on `::before` and keep the outline on the element (`fullscreen/answer/Answer.svelte`, `style.test.ts`, `components.test.ts`).
- **Frame a surface with a class of `design/base.css`, never its own drawing**: `.frame-glass` (with `.bracketed`) only where the mockup shows glass, `.frame-window`, `.frame-line` (`ui/Card.svelte` for a message) and `.frame-cut`; `design/scale.test.ts` holds the text sizes and the 4 px grid ([ADR-0163](../../../docs/decisions/ADR-0163-hud-visual-signature.md)).
- **Pin a visually hidden element to a corner, and keep the windows from scrolling as a document**: `.visually-hidden` without coordinates sits where the flow puts it and makes the page taller than the window; it takes `top: 0; left: 0`, `html, body` hide their overflow, and each screen scrolls in its own frame.
- **Give each block of text a box of its own with a height of whole lines, and follow a growing text on a scroll up only**: the text clips its overflow (`overflow: clip`), or words overflow under the last line and a scrolling box fades its first line (`fullscreen/answer/style.test.ts`). Only a move up suspends following, and a `ResizeObserver` on the text repins on a change of height (`fullscreen/answer/follow.ts`).
- **A frame scrolls its content in one area as wide as the space it gives it, and sets its face on its buttons from there**: a scroll area capped by a `max-width` puts its bar in the middle of a large screen; the journey scrolls the whole column right of the rail and centres a padded column inside. `Button` reads `--button-font` and `--button-tracking`, which the journey sets once for every step (`screens/journey-style.test.ts`).
- **Bound a dialog's content by the screen, never by `height: 100%` inside the frame**: a `<dialog>` sized by `max-height` has no definite height; the content caps itself by the screen.
- **Place a layer by the window's size, not the mockup's**: a layer drawn for the mockup's 900 px covers the core at the app's 800 px (`fullscreen/stage.ts`).
- **Style scroll bars with `::-webkit-scrollbar*` alone where WebView2 and WebKit run, and keep `scrollbar-width`/`scrollbar-color` behind `@supports not selector(::-webkit-scrollbar)`**: Chromium ignores the prefixed rules as soon as a standard one applies; headless Chromium hides scroll bars (`--hide-scrollbars`), so a capture shows none.
- **Give a demo's dates a time zone, and show a date as the language writes it**: the history's demo conversations are Paris times, so the bench captures with `timezoneId: "Europe/Paris"` and `vitest.config.ts` sets `TZ`. `Intl` writes « 1 décembre », French writes « 1er décembre » (`texts.history.dayOfMonth`).
- **A list that loads its next page when its end is in view checks the end only after a page that succeeded, and only with a layout**: retried after a failure it asks a refusing core in a loop, and a hidden list looks always at its end.

### Animation

- **Measure an animation's CPU in Chromium without a GPU before keeping its technique**: the central core drawn on one 2D canvas, with no draw when the frame did not change, stays within ENF-02; five SVG layers turned by CSS transforms cost far more at rest. Never drop a slow animation below 30 fps: the slow rings visibly step.
- **Carry an animation's state from frame to frame, never draw it from the clock's time alone**: `CoreClock` moves from the machine's time to the core's at its first message, and a state changes speed; carry the angles and the animation's time (`Spin`), cap a long step at one frame, and take the frames from the store's clock so a stopped demo draws the same image.

### Tests and captures

- **Mount a HUD part in the window the app opens, and test it on the app's store**: each window builds its own store fed by its own feed; `Orb.test.ts` mounts the orb on a `HudStore` fed by a `TauriSource`, and `MainWindow.test.ts` mounts `App` outside the demo. Look at a HUD change in the real window too, not only under `?demo=`.
- **Capture a HUD state by its demo instant, never in real time**: the capture bench steps `&t=` frame by frame and Playwright stops CSS animations. Measure the document's `scrollHeight` with every element the app mounts, not the demo's alone.
- **Name the files `node --test` runs by a glob**: Node 22 and 24 load `node --test <folder>/` as a module and fail, on Windows too; name them by a glob (`.github/scripts/**/*.test.mjs`) or one by one.
- **A demo that scrolls a section to a row scrolls again as the section's asynchronous rows arrive**: the settings demo scrolls until the row stays in view, bounded to 2 s. A row below a settings section's fold is not in its capture: give a new row its own demo that scrolls to it, in both themes.
- **Test a native `<dialog>` by the opening it asked for, not by `:modal`**: happy-dom opens it with `showModal()` but never matches `:modal`; spy on `showModal` and `show`.
- **Wait for a command's outcome, not its sending, before asserting what the HUD does after it**: wait for the outcome's state first (the approval card's buttons going idle).
- **Assert `aria-disabled` and the absence of `disabled`, not `document.activeElement`**: happy-dom does not move the focus of a button that becomes disabled.
- **Dispatch a `change` a Svelte handler must see with `{ bubbles: true }`**: Svelte 5 listens for `change` at the root.
- **Import a JSON file a front test checks**: under happy-dom `import.meta.url` is not a `file:` URL; import it (`capabilities/default.json` in `bridge/external.test.ts`).
- **A fake `IntersectionObserver` reports after `observe` in a microtask, as a browser does**: called back inside the effect that observes, its reads are tracked by Svelte and a mutation hangs the test. A demo answer is a copy per call, as over IPC, or a `$state.raw` list given the same array twice never sees a change.
