<script lang="ts">
  // Typing to Jarvis (EF-02). The mockup shows no field, so it
  // stays out of the composition until wanted: a small « Écrire » button,
  // or any character typed in the window, opens it with that character.
  // Enter sends `turn.submit`; Escape closes it (and does not reduce the
  // window). While a turn runs, « Arrêter » sends `turn.interrupt`. While
  // the model cannot answer, the field and its buttons are disabled: the
  // core would refuse the request.
  import { tick, untrack } from "svelte";
  import type { Send } from "../../bridge/send";
  import type { CommandOutcome } from "../../protocol/CommandOutcome";
  import { isRunning, type TurnView } from "../../stores/hud";
  import { texts } from "../../texts";
  import Button from "../../ui/Button.svelte";
  import { pickAttachments, withAttachments, ONE_GB, type Attachment } from "./attachments";
  import { takesKeys } from "../keys";
  import { acceptsImage, clipboardContent, saveImage } from "./clipboard";
  import { isTyping, refusal } from "./entry";

  let {
    turn,
    send,
    ready,
    speaking = false,
    listening = false,
    available = () => true,
    draft: initialDraft,
  }: {
    turn: TurnView | null;
    speaking?: boolean;
    listening?: boolean;
    available?: (id: string) => boolean;
    send: Send;
    /** Whether the model can answer a request (`canAnswer`). */
    ready: boolean;
    /** Opens the field with this text (the demo's typing). */
    draft?: string;
  } = $props();

  let open = $state(untrack(() => initialDraft !== undefined));
  let draft = $state(untrack(() => initialDraft ?? ""));
  let error: string | null = $state(null);
  let sending = $state(false);
  let field: HTMLInputElement | HTMLTextAreaElement | undefined = $state();
  let multiline = $state(false);
  let opener: HTMLButtonElement | undefined = $state();

  let container: HTMLDivElement;
  let files = $state<Attachment[]>([]);
  let pending = $state<Attachment[]>([]);
  let picking = $state(false);
  const running = $derived(isRunning(turn) && turn.id !== null);
  const stoppable = $derived(running || speaking || listening);

  function outside(event: Event) {
    if (open && !picking && !sending && !draft.trim() && !files.length && !pending.length
        && !event.composedPath().includes(container)) {
      open = false;
      error = null;
    }
  }

  function add(items: Attachment[]) {
    files = [...new Map([...files, ...items].map(file => [file.path, file])).values()];
  }

  function onpaste(event: ClipboardEvent) {
    if (event.defaultPrevented || !ready || picking || sending || !event.clipboardData) return;
    if (takesKeys(event.target) && event.target !== field) return;
    const files = event.clipboardData.files;
    const data = files?.[0] ?? event.clipboardData.getData("text/plain");
    if (!data) return;
    event.preventDefault();
    void paste(data);
  }

  async function paste(content?: string | Blob) {
    if (picking || sending || !ready) return;
    const start = field?.selectionStart ?? draft.length;
    const end = field?.selectionEnd ?? start;
    picking = true;
    open = true;
    error = null;
    let caret = start;
    try {
      const data = content ?? await clipboardContent();
      if (typeof data === "string") {
        if (!data) {
          error = texts.entry.pasteFailed;
          return;
        }
        const pasted = data.replace(/\r\n?/g, "\n");
        if (pasted.includes("\n")) multiline = true;
        draft = draft.slice(0, start) + pasted + draft.slice(end);
        caret += pasted.length;
      } else if (data.size > ONE_GB) {
        error = texts.entry.oversized;
      } else if (acceptsImage(data)) {
        try {
          const image = await saveImage(data);
          if (image) add([image]);
        } catch {
          error = texts.entry.saveFailed;
        }
      } else {
        error = texts.entry.pasteFile;
      }
    } catch {
      error = texts.entry.pasteFailed;
    } finally {
      picking = false;
      await tick();
      field?.focus();
      field?.setSelectionRange(caret, caret);
    }
  }

  async function pick(point = false) {
    if (picking || sending) return;
    picking = true;
    error = null;
    try {
      const chosen = await pickAttachments();
      if (!chosen.length) return;
      pending = point ? [] : chosen.filter(file => file.size > ONE_GB);
      add(chosen.filter(file => point || file.size <= ONE_GB));
    } catch {
      error = texts.entry.pickFailed;
    } finally {
      picking = false;
      field?.focus();
    }
  }
  const id = $props.id();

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
    draft = "";
    multiline = false;
    files = [];
    pending = [];
    error = null;
    await tick();
    opener?.focus();
  }

  function onwindowkey(event: KeyboardEvent): void {
    if (open || !ready || event.defaultPrevented || !isTyping(event)) return;
    event.preventDefault();
    void openWith(event.key);
  }

  function onfieldkey(event: KeyboardEvent): void {
    if (multiline && event.key === "Enter" && !event.shiftKey && !event.isComposing) {
      event.preventDefault();
      field?.form?.requestSubmit();
      return;
    }
    if (event.key !== "Escape" || picking || sending) return;
    // Closes the field only: the window's Escape would reduce it.
    event.preventDefault();
    void close();
  }

  async function submit(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    const text = draft.trim() || (files.length ? texts.entry.describe : "");
    if (text === "" || sending || picking || !ready || pending.length) return;
    const outcome = await run({ type: "turn.submit", text: withAttachments(text, files) });
    if (outcome !== null) await close();
  }

  async function stop(): Promise<void> {
    const current = running ? turn?.id : null;
    const wasSpeaking = speaking;
    const paused = await run({ type: "listen.pause" });
    const pauseError = paused ? null : error;
    if (current) await run({ type: "turn.interrupt", turnId: current });
    const interruptionError = error;
    if (wasSpeaking) await run({ type: "speech.stop" });
    error ??= interruptionError ?? pauseError;
  }

  /** Sends `command`; the outcome when the core took it, else `null` with the reason shown. */
  async function run(command: Parameters<Send>[0]): Promise<CommandOutcome | null> {
    sending = true;
    error = null;
    try {
      const outcome = await send(command);
      error = refusal(outcome);
      return error === null ? outcome : null;
    } catch {
      error = texts.entry.unreachable;
      return null;
    } finally {
      sending = false;
    }
  }
</script>

<svelte:window {onpaste} onkeydown={onwindowkey} onpointerdown={outside} onclick={outside} onfocusin={outside} />

<div class="composer" bind:this={container}>
  {#if open}
    <form onsubmit={submit}>
      <button type="button" class="attach" aria-label={texts.entry.attach} title={texts.entry.attach}
        disabled={sending || picking || !ready || pending.length > 0} onclick={() => void pick()}>+</button>
      <button type="button" class="paste" disabled={sending || picking || !ready} onclick={() => void paste()}>{texts.entry.paste}</button>
      <label class="visually-hidden" for={id}>{texts.entry.label}</label>
      {#if multiline}
        <textarea {id} bind:this={field} bind:value={draft} onkeydown={onfieldkey}
          rows="4" disabled={!ready} placeholder={texts.entry.placeholder}
          aria-invalid={error !== null ? true : undefined}
          aria-describedby={error !== null ? `${id}-error` : undefined}></textarea>
      {:else}
      <input
        {id}
        bind:this={field}
        bind:value={draft}
        onkeydown={onfieldkey}
        placeholder={texts.entry.placeholder}
        disabled={!ready}
        autocomplete="off"
        spellcheck="true"
        aria-invalid={error !== null ? true : undefined}
        aria-describedby={error !== null ? `${id}-error` : undefined}
      />
      {/if}
      <Button type="submit" size="compact" variant="primary" disabled={sending || picking || !ready || pending.length > 0 || (!files.length && draft.trim() === "")}>
        {texts.entry.send}
      </Button>
    </form>
  {:else}
    <button type="button" class="open" bind:this={opener} disabled={!ready} onclick={() => void openWith("")}>
      {texts.entry.open}
    </button>
  {/if}
  {#if stoppable}
    <Button size="compact" variant="danger" onclick={() => void stop()} disabled={sending}>{texts.entry.stop}</Button>
  {/if}
  {#if files.length || pending.length || error}
    <div class="context" aria-live="polite">
      {#each files as file (file.path)}
        <button type="button" title={file.path} aria-label={texts.entry.remove(file.name)} disabled={sending}
          onclick={() => files = files.filter(item => item.path !== file.path)}>
          {file.name} {file.reader ? "" : "· " + texts.entry.reference} ×
        </button>
      {/each}
      {#if pending.length}
        <p>{pending.map(file => file.name).join(", ")} · {texts.entry.oversized}</p>
        <button type="button" disabled={picking} onclick={() => void pick(true)}>{texts.entry.point}</button>
        <button type="button" disabled={picking} aria-label={texts.entry.dismiss} onclick={() => pending = []}>×</button>
      {/if}
      {#if files.some(f => f.reader === "files.read" && f.size > 256 * 1024 && !/\.(png|jpe?g)$/i.test(f.name))}<p>{texts.entry.preview}</p>{/if}
      {#if files.some(f => !f.reader)}<p>{texts.entry.mediaNote}</p>{/if}
      {#if files.some(f => f.reader === "files.read") && !available("jarvis.files")}<p>{texts.entry.enableFiles}</p>{/if}
      {#if files.some(f => f.reader === "docx.read_file") && !available("jarvis.office")}<p>{texts.entry.enableOffice}</p>{/if}
      {#if files.some(f => f.reader === "study.read_course") && !available("jarvis.study")}<p>{texts.entry.enableStudy}</p>{/if}
      {#if error}<p id="{id}-error" class="error" role="alert">{error}</p>{/if}
    </div>
  {/if}
</div>

<style>
  .composer {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-10);
  }

  form {
    display: flex;
    align-items: center;
    gap: var(--space-10);
  }

  /* Discreet: a line under the text, as the mockup's hairlines. */
  textarea { resize: vertical; max-height: 25vh; }
  input, textarea {
    box-sizing: border-box;
    width: clamp(100px, 30vw, 420px);
    min-height: var(--target-compact);
    padding: 0 var(--space-4);
    border: 0;
    border-bottom: var(--stroke-hairline) solid var(--color-line-strong);
    background: transparent;
    color: var(--color-text);
    font: var(--weight-regular) var(--text-body) var(--font-sans);
  }

  input::placeholder {
    color: var(--color-text-muted);
    opacity: 1;
  }

  input:focus-visible, textarea:focus-visible {
    outline: none;
    border-bottom-color: var(--color-accent);
  }

  input[aria-invalid="true"] {
    border-bottom-color: var(--color-danger);
  }

  .attach, .paste, .context button {
    background: transparent;
    border: var(--stroke-hairline) solid var(--color-line-strong);
    color: var(--color-text);
    cursor: pointer;
    min-height: var(--target-compact);
    padding: 0 var(--space-10);
    max-width: 100%;
    overflow-wrap: anywhere;
  }
  .attach { font-size: var(--text-body); border-radius: 50%; min-width: var(--target-compact); }
  .paste { border: 0; font: inherit; padding: 0 var(--space-4); }
  .attach:hover, .paste:hover, .context button:hover { color: var(--color-accent); }
  .open {
    text-transform: uppercase;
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

  .open:disabled {
    cursor: default;
    opacity: var(--opacity-disabled);
  }

  input:disabled {
    opacity: var(--opacity-disabled);
  }

  .open:hover:enabled {
    color: var(--color-text);
  }

  .open:focus-visible {
    outline: var(--focus-ring);
  }

  .context {
    width: min(80vw, 520px);
    max-height: 25vh;
    overflow: auto;
    text-align: center;
    overflow-wrap: anywhere;
    padding: var(--space-10);
    background: var(--color-bg, Canvas);
    color: var(--color-text);
    position: absolute;
    bottom: 100%;
    left: 50%;
    transform: translateX(-50%);
    margin: 0 0 var(--space-6);
  }
  .context p { margin: var(--space-6) 0; }
  .error {
    font-size: var(--text-caption);
    color: var(--color-danger);
  }
</style>
