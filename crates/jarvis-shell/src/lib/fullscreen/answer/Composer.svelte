<script lang="ts">
  // Typing to Jarvis (EF-02). The mockup shows no field, so it
  // stays out of the composition until wanted: a small « Écrire » button,
  // or any character typed in the window, opens it with that character.
  // Enter sends `turn.submit`; Escape closes it (and does not reduce the
  // window), and so does a click elsewhere while it is empty. « + » attaches
  // files, which the request carries as paths (`attachments.ts`); a paste
  // anywhere in the window lands here, its text in the field, its image in a
  // file the user saves (`clipboard.ts`). « Arrêter » silences the answer,
  // then pauses listening and keeps the conversation (ADR-0127); with no
  // answer to cut, the same button is named for the pause. While
  // the model cannot answer, the field and its buttons are disabled: the
  // core would refuse the request. The minimal view has no « Écrire » nor
  // « Pause »: typing still opens the field, and « Arrêter » shows while there
  // is an answer to cut.
  import { tick, untrack } from "svelte";
  import type { Send } from "../../bridge/send";
  import type { CommandOutcome } from "../../protocol/CommandOutcome";
  import { isRunning, type TurnView } from "../../stores/hud";
  import { type Sentence, texts } from "../../texts";
  import Button from "../../ui/Button.svelte";
  import FileChips from "../../ui/FileChips.svelte";
  import { takesKeys } from "../keys";
  import { joined, pickFiles } from "./attachments";
  import { isImage, pastedBy, readClipboard, saveImage, type Pasted } from "./clipboard";
  import { isTyping, refusal } from "./entry";

  let {
    turn,
    speaking,
    listening,
    send,
    ready,
    draft: initialDraft,
    attached = [],
    minimal = false,
    onfocuslost,
  }: {
    turn: TurnView | null;
    /** Whether Jarvis's voice sounds, which can outlast the turn. */
    speaking: boolean;
    /** Whether Jarvis listens (`listen.state` is `active`). */
    listening: boolean;
    send: Send;
    /** Whether the model can answer a request (`canAnswer`). */
    ready: boolean;
    /** Opens the field with this text (the demo's typing). */
    draft?: string;
    /** The files of that text (the demo's). */
    attached?: readonly string[];
    /** Whether the minimal view is on. */
    minimal?: boolean;
    /** Takes the focus when none of the entry's controls is left to hold it. */
    onfocuslost?: () => void;
  } = $props();

  let open = $state(untrack(() => initialDraft !== undefined));
  let draft = $state(untrack(() => initialDraft ?? ""));
  let error: Sentence | null = $state(null);
  let files: readonly string[] = $state.raw(untrack(() => attached));
  let sending = $state(false);
  /** A system dialog is open, or the clipboard is being read. */
  let choosing = $state(false);
  /** The text has several lines: the field shows them. */
  let multiline = $state(false);
  let composer: HTMLDivElement | undefined = $state();
  let field: HTMLInputElement | HTMLTextAreaElement | undefined = $state();
  let opener: HTMLButtonElement | undefined = $state();
  let suspender: HTMLButtonElement | undefined = $state();

  /** Whether there is an answer to cut; else the button only pauses listening. */
  const answering = $derived(isRunning(turn) || speaking);
  const busy = $derived(sending || choosing);
  const empty = $derived(draft.trim() === "" && files.length === 0);
  /** Whether that button shows. */
  const stoppable = $derived(answering || (listening && !minimal));
  const id = $props.id();

  /** What the field has on one line and on several. */
  const entry = $derived({
    onkeydown: onfieldkey,
    placeholder: texts.entry.placeholder,
    disabled: !ready,
    autocomplete: "off" as const,
    spellcheck: true,
    "aria-invalid": error !== null ? true : undefined,
    "aria-describedby": error !== null ? `${id}-error` : undefined,
  });

  $effect(() => {
    if (open) field?.focus();
  });

  async function openWith(text: string): Promise<void> {
    draft = text;
    error = null;
    open = true;
    await tick();
    field?.setSelectionRange(draft.length, draft.length);
  }

  async function close(): Promise<void> {
    open = false;
    clear();
    await tick();
    keepFocus(opener);
  }

  function keepFocus(control: HTMLElement | null | undefined): void {
    if (control) control.focus();
    else onfocuslost?.();
  }

  function clear(): void {
    draft = "";
    files = [];
    multiline = false;
    error = null;
  }

  /** A click elsewhere puts an empty field away; it keeps the focus it gave. */
  function onwindowclick(event: MouseEvent): void {
    if (!open || busy || !empty || (composer && event.composedPath().includes(composer))) return;
    open = false;
    clear();
  }

  function onwindowpaste(event: ClipboardEvent): void {
    if (!ready || busy || event.defaultPrevented || event.clipboardData === null) return;
    const inField = field !== undefined && event.target === field;
    // Another field of the window keeps its own paste.
    if (!inField && takesKeys(event.target)) return;
    const pasted = pastedBy(event.clipboardData);
    // The browser pastes a line in the field itself, and can undo it.
    if (inField && pasted.text !== "" && (multiline || !/[\r\n]/.test(pasted.text))) return;
    if (pasted.text === "" && pasted.files.length === 0) return;
    event.preventDefault();
    void choose(() => take(pasted), () => texts.entry.pasteFailed);
  }

  /** Puts what was pasted in the request. */
  async function take(pasted: Pasted): Promise<void> {
    open = true;
    if (pasted.text !== "") return insert(pasted.text.replace(/\r\n?/g, "\n"));
    if (pasted.files.length === 0) {
      error = () => texts.entry.pasteNothing;
      return;
    }
    for (const file of pasted.files) {
      if (!isImage(file)) {
        error = () => texts.entry.pasteFile;
        continue;
      }
      const path = await saveImage(file).catch(() => {
        error = () => texts.entry.saveFailed;
        return null;
      });
      if (path !== null) files = joined(files, [path]);
    }
  }

  /** Writes `text` over the field's selection, the caret after it. */
  async function insert(text: string): Promise<void> {
    const start = field?.selectionStart ?? draft.length;
    const end = field?.selectionEnd ?? start;
    draft = draft.slice(0, start) + text + draft.slice(end);
    multiline ||= text.includes("\n");
    await tick();
    field?.setSelectionRange(start + text.length, start + text.length);
  }

  function remove(path: string): void {
    files = files.filter((file) => file !== path);
    // The button pressed is gone.
    field?.focus();
  }

  async function pick(): Promise<void> {
    files = joined(files, await pickFiles());
  }

  /** Runs `action`, which waits for a system dialog or the clipboard; `failed` when it could not. */
  async function choose(action: () => Promise<void>, failed: Sentence): Promise<void> {
    if (!ready || busy) return;
    choosing = true;
    error = null;
    try {
      await action();
    } catch {
      error = failed;
    } finally {
      choosing = false;
      await tick();
      field?.focus();
    }
  }

  function onwindowkey(event: KeyboardEvent): void {
    if (open || !ready || event.defaultPrevented || !isTyping(event)) return;
    event.preventDefault();
    void openWith(event.key);
  }

  function onfieldkey(event: KeyboardEvent): void {
    // Enter sends from the field of several lines too; Shift + Enter adds one.
    if (multiline && event.key === "Enter" && !event.shiftKey && !event.isComposing) {
      event.preventDefault();
      field?.form?.requestSubmit();
      return;
    }
    if (event.key !== "Escape") return;
    // Closes the field only: the window's Escape would reduce it.
    event.preventDefault();
    if (!busy) void close();
  }

  async function submit(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    if (empty || busy || !ready) return;
    // Empty with files alone: the core words it for the model.
    const text = draft.trim();
    const attachments = files.length > 0 ? [...files] : null;
    const outcome = await run({ type: "turn.submit", text, attachments });
    if (outcome !== null) await close();
  }

  async function suspend(): Promise<void> {
    if (sending) return;
    await run({ type: "conversation.suspend" });
  }

  // The button goes once Jarvis is silent and paused, or in the minimal view
  // once silent: the focus it held goes to the entry, not to `<body>`.
  $effect.pre(() => {
    if (stoppable || suspender === undefined) return;
    if (document.activeElement !== suspender) return;
    void tick().then(() => keepFocus(field ?? opener));
  });

  /** Sends `command`; the outcome when the core took it, else `null` with the reason shown. */
  async function run(command: Parameters<Send>[0]): Promise<CommandOutcome | null> {
    sending = true;
    error = null;
    try {
      const outcome = await send(command);
      error = refusal(outcome) === null ? null : () => refusal(outcome) ?? "";
      return error === null ? outcome : null;
    } catch {
      error = () => texts.entry.unreachable;
      return null;
    } finally {
      sending = false;
    }
  }
</script>

<svelte:window onkeydown={onwindowkey} onclick={onwindowclick} onpaste={onwindowpaste} />

<div class="composer" class:beside={answering || listening} bind:this={composer}>
  {#if open}
    <form onsubmit={submit}>
      <button
        type="button"
        class="tool attach"
        aria-label={texts.entry.attach}
        title={texts.entry.attach}
        aria-disabled={busy || !ready}
        onclick={() => void choose(pick, () => texts.entry.pickFailed)}>+</button
      >
      <button
        type="button"
        class="tool"
        aria-disabled={busy || !ready}
        onclick={() => void choose(async () => take(await readClipboard()), () => texts.entry.pasteFailed)}
      >
        {texts.entry.paste}
      </button>
      <label class="visually-hidden" for={id}>{texts.entry.label}</label>
      {#if multiline}
        <textarea {id} bind:this={field} bind:value={draft} rows="4" {...entry}></textarea>
      {:else}
        <input {id} bind:this={field} bind:value={draft} {...entry} />
      {/if}
      <Button
        type="submit"
        size="compact"
        variant="primary"
        disabled={!ready || empty}
        aria-disabled={busy || undefined}
      >
        {texts.entry.send}
      </Button>
    </form>
  {:else if !minimal}
    <button type="button" class="open" bind:this={opener} disabled={!ready} onclick={() => void openWith("")}>
      {texts.entry.open}
    </button>
  {/if}
  {#if stoppable}
    <Button
      size="compact"
      variant={answering ? "danger" : "secondary"}
      bind:ref={suspender}
      onclick={() => void suspend()}
      aria-disabled={sending}
    >
      {answering ? texts.entry.stop : texts.entry.pause}
    </Button>
  {/if}
  {#if files.length > 0 || error !== null}
    <div class="above">
      {#if error !== null}
        <p id="{id}-error" class="error" role="alert">{error()}</p>
      {/if}
      {#if open && files.length > 0}
        <FileChips paths={files} {busy} onremove={remove} />
      {/if}
    </div>
  {/if}
</div>

<style>
  .composer {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-8);
  }

  form {
    display: flex;
    align-items: center;
    gap: var(--space-8);
  }

  /* Discreet: a line under the text, as the mockup's hairlines. Its width
     leaves the telemetry on two lines at 1280 px beside the longest button. */
  input,
  textarea {
    box-sizing: border-box;
    width: clamp(220px, 24vw, 420px);
    min-height: var(--target-min);
    padding: 0 var(--space-4);
    border: 0;
    border-bottom: var(--stroke-hairline) solid var(--color-line-strong);
    background: transparent;
    color: var(--color-text);
    font: var(--weight-regular) var(--text-body) var(--font-sans);
  }

  textarea {
    max-height: 25vh;
    line-height: var(--leading-body);
    resize: none;
  }

  /* Beside « Mettre l'écoute en pause », the row leaves the voice's button in
     the window, 960 px wide at least: 830 px is the rest of the row. */
  .beside input,
  .beside textarea {
    width: clamp(130px, min(24vw, 100vw - 830px), 420px);
  }

  input::placeholder {
    color: var(--color-text-muted);
    opacity: 1;
  }

  input:focus-visible,
  textarea:focus-visible {
    outline: none;
    border-bottom-color: var(--color-accent);
  }

  input[aria-invalid="true"],
  textarea[aria-invalid="true"] {
    border-bottom-color: var(--color-danger);
  }

  .open,
  .tool {
    min-height: var(--target-compact);
    padding: 0 var(--space-12);
    border: 0;
    background: none;
    color: var(--color-text-muted);
    font-family: var(--font-condensed);
    font-size: var(--text-small);
    letter-spacing: var(--tracking-button);
    cursor: pointer;
  }

  .tool {
    padding: 0 var(--space-4);
  }

  .open {
    min-height: var(--target-min);
  }

  .attach {
    min-width: var(--target-compact);
    font-size: var(--text-heading);
  }

  .open:disabled,
  .tool[aria-disabled="true"] {
    cursor: default;
    opacity: var(--opacity-disabled);
  }

  input:disabled,
  textarea:disabled {
    opacity: var(--opacity-disabled);
  }

  .open:hover:enabled,
  .tool:hover:not([aria-disabled="true"]) {
    color: var(--color-text);
  }

  .open:focus-visible,
  .tool:focus-visible {
    outline: var(--focus-ring);
  }

  /* Over the answer's end: on a ground of its own, never past a quarter of
     the window. */
  .above {
    position: absolute;
    bottom: 100%;
    left: 50%;
    transform: translateX(-50%);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-4);
    box-sizing: border-box;
    width: max-content;
    max-width: min(80vw, 560px);
    max-height: 25vh;
    overflow-y: auto;
    margin: 0 0 var(--space-4);
    padding: var(--space-4);
    background: var(--color-surface);
  }

  .error {
    margin: 0;
    text-align: center;
    font-size: var(--text-small);
    color: var(--color-danger);
  }
</style>
