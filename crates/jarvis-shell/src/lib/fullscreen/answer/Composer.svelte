<script lang="ts">
  // The entry (EF-02), always there: « + », the field and one button
  // (`ActionButton.svelte`). Enter sends `turn.submit`, and any character
  // typed in the window lands in the field. « + » attaches files, which the
  // request carries as paths (`attachments.ts`); a paste anywhere in the window
  // lands here, its text in the field, its image in a file the user saves
  // (`clipboard.ts`). The files and what was refused show over the line. While
  // the model cannot answer, the field is read-only and says so: the core would
  // refuse the request. The minimal view shows the line only while it holds
  // something, has the focus, or there is an answer to cut.
  import { onMount, tick, untrack } from "svelte";
  import type { Send } from "../../bridge/send";
  import type { CommandOutcome } from "../../protocol/CommandOutcome";
  import { isRunning, type TurnView } from "../../stores/hud";
  import { type Sentence, texts } from "../../texts";
  import IconButton from "../../ui/IconButton.svelte";
  import FileChips from "../../ui/FileChips.svelte";
  import TextArea from "../../ui/TextArea.svelte";
  import TextField from "../../ui/TextField.svelte";
  import Message from "../../ui/Message.svelte";
  import type { VoiceHealth } from "../../protocol/VoiceHealth";
  import type { VoiceMode } from "../../protocol/VoiceMode";
  import { takesKeys } from "../keys";
  import type { Hold } from "../microphone/hold";
  import { primaryAction, type ActionKind } from "./action";
  import ActionButton from "./ActionButton.svelte";
  import { joined, pickFiles } from "./attachments";
  import { isImage, pastedBy, saveImage, type Pasted } from "./clipboard";
  import { isTyping, refusal } from "./entry";

  let {
    turn,
    speaking,
    listening,
    send,
    ready,
    mode,
    voice,
    hold,
    draft: initialDraft,
    attached = [],
    minimal = false,
    onraised,
  }: {
    turn: TurnView | null;
    /** Whether Jarvis's voice sounds, which can outlast the turn. */
    speaking: boolean;
    /** Whether Jarvis listens (`listen.state` is `active`). */
    listening: boolean;
    send: Send;
    /** Whether the model can answer a request (`canAnswer`). */
    ready: boolean;
    /** The voice's mode and health; `null` until the core said them. */
    mode: VoiceMode | null;
    voice: VoiceHealth | null;
    /** Push to talk, shared with the window's Space. */
    hold: Hold;
    /** The field holds this text, and the focus (the demo's typing). */
    draft?: string;
    /** The files of that text (the demo's). */
    attached?: readonly string[];
    /** Whether the minimal view is on. */
    minimal?: boolean;
    /** The height of the line and what shows over it, which the answer leaves room for. */
    onraised?: (height: number) => void;
  } = $props();

  let draft = $state(untrack(() => initialDraft ?? ""));
  let error: Sentence | null = $state(null);
  let files: readonly string[] = $state.raw(untrack(() => attached));
  let sending = $state(false);
  /** A system dialog is open, or a pasted image is being saved. */
  let choosing = $state(false);
  /** The text has several lines: the field shows them. */
  let multiline = $state(false);
  let focused = $state(false);
  let lineHeight = $state(0);
  let trayHeight = $state(0);
  let line: HTMLDivElement | undefined = $state();
  let field: HTMLInputElement | HTMLTextAreaElement | undefined = $state();

  /** Whether there is an answer to cut. */
  const answering = $derived(isRunning(turn) || speaking);
  const busy = $derived(sending || choosing);
  const empty = $derived(draft.trim() === "" && files.length === 0);
  const action = $derived(primaryAction({ answering, waiting: !empty, listening, ready, mode, voice }));
  const shown = $derived(!minimal || !empty || answering || focused || error !== null);
  const tray = $derived(files.length > 0 || error !== null);
  const id = $props.id();

  const placeholder = $derived.by(() => {
    if (!ready) return texts.entry.modelNotReady;
    if (voice?.state === "no_device") return texts.entry.noDevice;
    if (voice?.state === "failed") return texts.entry.voiceUnavailable;
    return texts.entry.placeholder;
  });

  /** What the field has on one line and on several. */
  const entry = $derived({
    onkeydown: onfieldkey,
    placeholder,
    readonly: !ready,
    "data-entry": true,
    autocomplete: "off" as const,
    spellcheck: true,
    "aria-invalid": error !== null ? true : undefined,
    "aria-describedby": error !== null ? `${id}-error` : undefined,
  });

  onMount(() => {
    if (initialDraft !== undefined) field?.focus();
  });

  $effect(() => {
    // The measure of a tray that is gone stays: only one that shows counts.
    onraised?.(lineHeight + (tray ? trayHeight : 0));
  });

  function clear(): void {
    const held = document.activeElement === field;
    draft = "";
    files = [];
    error = null;
    if (!multiline) return;
    multiline = false;
    // The field of one line replaces the other under the focus.
    if (held) void tick().then(() => field?.focus());
  }

  /** The focus left the line: moving between its field and its buttons keeps it. */
  function onfocusout(event: FocusEvent & { currentTarget: HTMLElement }): void {
    if (!(event.relatedTarget instanceof Node && event.currentTarget.contains(event.relatedTarget))) focused = false;
  }

  /** A click elsewhere puts away what was refused, with nothing waiting to be sent. */
  function onwindowclick(event: MouseEvent): void {
    if (busy || !empty || (line && event.composedPath().includes(line))) return;
    error = null;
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
    if (busy) return;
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

  /** A character typed in the window lands in the field. */
  async function onwindowkey(event: KeyboardEvent): Promise<void> {
    if (!ready || event.defaultPrevented || !isTyping(event)) return;
    event.preventDefault();
    await insert(event.key);
    // The minimal view shows the line once it holds the character.
    field?.focus();
  }

  function onfieldkey(event: KeyboardEvent): void {
    // Shift + Enter adds a line to the field of several.
    if (event.key === "Enter" && !event.isComposing && !(multiline && event.shiftKey)) {
      event.preventDefault();
      void submit();
      return;
    }
    if (event.key !== "Escape") return;
    // Leaves the field only, and puts away what was refused: the next Escape
    // reduces the window.
    event.preventDefault();
    error = null;
    field?.blur();
  }

  async function submit(): Promise<void> {
    if (empty || busy || !ready) return;
    // Empty with files alone: the core words it for the model.
    const text = draft.trim();
    const attachments = files.length > 0 ? [...files] : null;
    const outcome = await run({ type: "turn.submit", text, attachments }, () => texts.entry.unreachable);
    if (outcome !== null) clear();
  }

  function press(kind: ActionKind): void {
    if (kind === "send") void submit();
    else if (sending) return;
    else if (kind === "talk") void wake();
    else void run({ type: "conversation.suspend" }, () => texts.entry.unreachable);
  }

  async function wake(): Promise<void> {
    sending = true;
    error = null;
    try {
      const outcome = await send({ type: "listen.wake" });
      if (outcome.status === "rejected") error = () => texts.microphone.wakeRefused;
    } catch {
      error = () => texts.microphone.wakeUnreachable;
    } finally {
      sending = false;
    }
  }

  /** Sends `command`; the outcome when the core took it, else `null` with the reason shown. */
  async function run(command: Parameters<Send>[0], unreachable: Sentence): Promise<CommandOutcome | null> {
    sending = true;
    error = null;
    try {
      const outcome = await send(command);
      error = refusal(outcome) === null ? null : () => refusal(outcome) ?? "";
      return error === null ? outcome : null;
    } catch {
      error = unreachable;
      return null;
    } finally {
      sending = false;
    }
  }
</script>

<svelte:window onkeydown={(event) => void onwindowkey(event)} onpaste={onwindowpaste} onclick={onwindowclick} />

<div
  bind:this={line}
  class="composer text-body"
  class:hidden={!shown}
  class:multiline
  bind:offsetHeight={lineHeight}
  onfocusin={() => (focused = true)}
  {onfocusout}
>
  <IconButton
    label={texts.entry.attach}
    icon="plus"
    tip="above-start"
    aria-disabled={busy}
    onmousedown={(event) => event.preventDefault()}
    onclick={() => void choose(pick, () => texts.entry.pickFailed)}
  />
  {#if multiline}
    <TextArea label={texts.entry.label} variant="line" rows={4} bind:ref={field} bind:value={draft} {...entry} />
  {:else}
    <TextField label={texts.entry.label} variant="line" bind:ref={field} bind:value={draft} {...entry} />
  {/if}
  <ActionButton
    {action}
    {hold}
    busy={sending || (choosing && action.kind === "send")}
    onpress={press} describedBy={error !== null ? `${id}-error` : undefined} />
  {#if tray}
    <div class="tray" bind:offsetHeight={trayHeight}>
      {#if error !== null}
        <Message id="{id}-error" tone="error" class="composer-error" role="alert">{error()}</Message>
      {/if}
      {#if files.length > 0}
        <FileChips paths={files} {busy} onremove={remove} />
      {/if}
    </div>
  {/if}
</div>

<style>
  .composer {
    position: relative;
    box-sizing: border-box;
    display: grid;
    grid-template-columns: var(--target-min) minmax(0, 1fr) var(--target-min);
    align-items: center;
    width: 100%;
    height: var(--target-min);
    border-bottom: var(--stroke-hairline) solid var(--color-line-strong);
  }

  .composer:focus-within {
    border-color: var(--color-accent);
  }

  .composer:has(:global([aria-invalid="true"])) {
    border-color: var(--color-danger);
  }

  .composer.hidden {
    visibility: hidden;
  }

  /* Several lines grow upwards: the buttons stay at the bottom. */
  .composer.multiline {
    height: auto;
    align-items: end;
  }

  /* One line is as high as the line it is written on. */
  .composer :global(.hud-field),
  .composer :global(input) {
    height: 100%;
  }

  .tray {
    position: absolute;
    bottom: 100%;
    left: 50%;
    transform: translateX(-50%);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-8);
    width: max-content;
    max-width: min(var(--width-prose), 100vw - 2 * var(--edge-x));
    /* Two rows of files, then it scrolls: the answer keeps its room. */
    max-height: min(var(--size-entry-height), calc(2 * var(--target-min) + var(--space-8)));
    overflow-y: auto;
    padding-bottom: var(--space-12);
    /* Over the function windows, which stop at the line: a file's cross
       stays reachable. Under the dialogs and the card. */
    z-index: calc(var(--layer-dialog) - 1);
  }

  /* The line's tooltips open upwards, over the tray. */
  .composer > :global(.action > .tooltip) {
    z-index: var(--layer-dialog);
  }

  /* Read over what a window shows under them. */
  .tray :global(.chip),
  .tray :global(.composer-error) {
    background: var(--color-bg);
  }

  :global(.composer-error) {
    text-align: center;
  }
</style>
