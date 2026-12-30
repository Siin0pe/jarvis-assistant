<script lang="ts">
  // The approval card (mockup 02): what Jarvis waits for the
  // user's answer on, the exact value, the folder, the text from outside the
  // step may come from (ADR-0030), and the answers the core takes
  // (ADR-0010, ADR-0028). It shows what it is given and calls `onanswer`;
  // `Approval.svelte` opens it, closes it and sends the answer.
  import { cardArrives } from "../popups/card-waits";
  import Button from "../ui/Button.svelte";
  import { stopHeldEnter } from "../ui/held";
  import type { Lang } from "../protocol/Lang";
  import type { PermissionRequest } from "../protocol/PermissionRequest";
  import type { UserDecision } from "../protocol/UserDecision";
  import { language } from "../language.svelte";
  import { localized } from "../localized";
  import { texts } from "../texts";
  import { askedCalls, connectionCard, enterRuns, keyAnswer, question, quoted, voiceHint } from "./card";

  let {
    request,
    lang,
    listening,
    onanswer,
    shown = 1,
    busy = false,
    error = null,
    keepTypingFocus = false,
    onunfocused,
  }: {
    /** The card's request, from `permission.request`. */
    request: PermissionRequest;
    /** The turn's language, the one the core words the calls in (WCAG 3.1.2). */
    lang: Lang | undefined;
    /** Whether the voice listens: a spoken answer is then possible. */
    listening: boolean;
    /** Called with the user's answer. */
    onanswer: (decision: UserDecision) => void;
    /** How far in the card is, from 0 (out) to 1 (in place). */
    shown?: number;
    /** While an answer is on its way: the buttons wait. */
    busy?: boolean;
    /** Why the last answer did not go through. */
    error?: string | null;
    /** Leaves the focus on a filled text field or a shortcut being recorded. */
    keepTypingFocus?: boolean;
    /** Reports whether the card opened without taking the focus, then `false` on exit. */
    onunfocused?: (unfocused: boolean) => void;
  } = $props();

  const id = $derived(`approval-${request.plan.id}`);
  const asked = $derived(askedCalls(request));
  const account = $derived(request.links);
  const connection = $derived(connectionCard(request));
  const earlierId = $derived(asked.some((call) => call.reason === "earlier_id"));
  const hint = $derived(voiceHint(request, listening));
  const sources = $derived(request.plan.untrustedSources);

  const TEXT_INPUT_TYPES = new Set(["text", "search", "url", "email", "tel", "password", "number"]);

  /** Whether the user is typing in `element`, or recording a shortcut on it. */
  function isTyping(element: Element | null): boolean {
    if (element === null) return false;
    if (element instanceof HTMLTextAreaElement) {
      return !element.disabled && !element.readOnly && element.value.trim() !== "";
    }
    if (element instanceof HTMLInputElement) {
      return TEXT_INPUT_TYPES.has(element.type) && !element.disabled && !element.readOnly && element.value.trim() !== "";
    }
    if (element instanceof HTMLElement) {
      if (element.hasAttribute("data-recording-shortcut")) return true;
      if (element.isContentEditable) return (element.textContent ?? "").trim() !== "";
    }
    return false;
  }

  /**
   * The card takes the focus on arrival (a non-modal dialog, ENF-07) and
   * gives it back where it was when it leaves. When `keepTypingFocus` is set,
   * a filled text field or a shortcut being recorded keeps the focus so Enter
   * never runs the step by mistake. A focus the user moved elsewhere stays:
   * only one still inside the card, or lost to the page, goes back (the rule
   * of `PopupFrame`).
   */
  function present(node: HTMLElement) {
    const before = document.activeElement;
    const defer = keepTypingFocus && isTyping(before);
    // First: a modal popup would leave the card inert, and its focus refused.
    const leave = cardArrives();
    if (defer) {
      onunfocused?.(true);
    } else {
      node.focus({ preventScroll: true });
    }
    return {
      destroy() {
        if (defer) onunfocused?.(false);
        const active = document.activeElement;
        const ours = active === null || active === document.body || node.contains(active);
        if (ours && before instanceof HTMLElement && before.isConnected) before.focus({ preventScroll: true });
        // Last: a popup that comes back modal takes the focus from the page under it.
        leave();
      },
    };
  }

  function onkeydown(event: KeyboardEvent): void {
    // An answer is a new press: a key held since before the card, or one that
    // ends a composition, answers nothing.
    if (event.defaultPrevented || event.repeat || event.isComposing) return;
    // Enter on a button presses that button; on the card itself it runs,
    // when the step is not risky.
    if (event.key === "Enter" && event.target !== event.currentTarget) return;
    const answer = keyAnswer(event.key, request);
    if (answer === null) return;
    // Escape would also reduce the full screen (`MainWindow`), even while
    // an answer is on its way.
    event.preventDefault();
    if (!busy) onanswer(answer);
  }
</script>

<div
  class="card"
  data-approval-card
  role="dialog"
  aria-labelledby="{id}-title"
  aria-describedby="{id}-body"
  tabindex="-1"
  style:opacity={shown}
  style:transform={shown < 1 ? `translateY(${(1 - shown) * 14}px)` : undefined}
  use:present
  onkeydowncapture={stopHeldEnter}
  {onkeydown}
>
  <p class="kicker" id="{id}-title">{texts.approval.waiting}</p>
  <div class="calls" id="{id}-body">
    {#each asked as call (call.call.id)}
      <div class="call">
        {#if call.connection !== null}
          <h2>{call.connection.service}</h2>
          <p
            class="tag"
            class:trusted={call.connection.server.official}
            class:warned={!call.connection.server.official}
          >
            {call.connection.server.official
              ? texts.connections.dialog.official
              : texts.connections.dialog.unofficial}
          </p>
          <p class="gives">{texts.connections.dialog.opensText}</p>
          <dl class="facts">
            <dt>{texts.connections.address}</dt>
            <dd><code>{call.connection.server.url}</code></dd>
            <dt>{texts.connections.dialog.foundIn}</dt>
            <dd>{texts.connections.dialog.origins[call.connection.server.origin]}</dd>
            <dt>{texts.connections.dialog.signIn}</dt>
            <dd>
              {call.connection.server.official
                ? texts.connections.dialog.yourAccount(call.connection.service)
                : texts.connections.dialog.unknownSignIn}
            </dd>
          </dl>
          {#if !call.connection.server.official}
            <p class="connection-warning" role="note">
              <strong>{texts.connections.dialog.beforeContinuing}</strong>
              {" "}{texts.connections.dialog.unofficialAdvice}
            </p>
          {/if}
        {:else}
          <h2 {lang}>{question(call)}</h2>
          {#if call.value !== null && account !== null}
            <!-- What linking the account gives, in Jarvis's words: a sentence. -->
            <p class="gives" {lang}>{call.value}</p>
          {:else if call.value !== null}
            <code class="value">{call.value}</code>
          {/if}
          {#if call.folder !== null}
            <p class="folder">{texts.approval.folder} <code>{call.folder}</code></p>
          {/if}
        {/if}
      </div>
    {/each}
    {#if earlierId}
      <p class="earlier-id" role="note">{texts.approval.earlierId}</p>
    {/if}
    {#if sources.length > 0}
      <p class="untrusted" role="note">
        <span aria-hidden="true">⚠</span>
        {texts.approval.untrusted(quoted(sources))}
      </p>
    {/if}
  </div>

  <div class="answers">
    <!-- `aria-disabled`, not `disabled`: the button pressed keeps the focus,
         so a second answer or Escape still reaches the card. -->
    <Button variant="primary" aria-disabled={busy} onclick={() => { if (!busy) onanswer("allow_once"); }}>
      {connection !== null
        ? connection.server.official
          ? texts.approval.addConnection
          : texts.approval.addConnectionAnyway
        : account === null
          ? texts.approval.run
          : localized(account, language())}
    </Button>
    <Button aria-disabled={busy} onclick={() => { if (!busy) onanswer("deny"); }}>
      {account === null ? texts.approval.no : texts.approval.notNow}
    </Button>
  </div>
  {#if request.always !== "never"}
    <Button size="compact" aria-disabled={busy} onclick={() => { if (!busy) onanswer("always_allow"); }}>
      {texts.approval.alwaysTool}
    </Button>
  {/if}

  {#if error !== null}
    <p class="error" role="alert">{error}</p>
  {/if}
  {#if hint !== null}
    <p class="hint">{hint === "both" ? texts.approval.voiceBoth : texts.approval.voiceNo}</p>
  {/if}
  <p class="hint keys">{enterRuns(request) ? texts.approval.keysRun : texts.approval.keysNo}</p>
</div>

<style>
  /* The mockup's card: amber hairline, opaque ground, 12 px chamfers. The shape
     is drawn on `::before` and `::after`, so the focus ring is not cut
     (WCAG 2.4.7, as the buttons). */
  .card {
    --chamfer-card: 12px;
    --clip-card: polygon(
      var(--chamfer-card) 0,
      100% 0,
      100% calc(100% - var(--chamfer-card)),
      calc(100% - var(--chamfer-card)) 100%,
      0 100%,
      0 var(--chamfer-card)
    );
    position: relative;
    isolation: isolate;
    box-sizing: border-box;
    width: 400px;
    max-width: 100%;
    padding: var(--space-24);
    display: flex;
    flex-direction: column;
    gap: var(--space-12);
    color: var(--color-text);
    font-family: var(--font-sans);
  }

  .card::before,
  .card::after {
    content: "";
    position: absolute;
    z-index: -1;
    clip-path: var(--clip-card);
  }

  .card::before {
    inset: 0;
    background: color-mix(in srgb, var(--color-warning) 45%, transparent);
  }

  .card::after {
    inset: 1px;
    background: var(--color-surface);
  }

  /* Focused on arrival so its keys answer and a screen reader reads it:
     a landmark, not a control (as the screens' headings); its buttons keep
     their ring. */
  .card:focus {
    outline: none;
  }

  p,
  h2 {
    margin: 0;
  }

  .kicker {
    font-family: var(--font-condensed);
    font-size: var(--text-small);
    color: var(--color-warning);
  }

  .calls,
  .call {
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
  }

  .calls {
    gap: var(--space-12);
  }

  h2 {
    font-size: var(--text-heading);
    font-weight: var(--weight-medium);
    overflow-wrap: anywhere;
  }

  code {
    font-family: ui-monospace, "SF Mono", Consolas, monospace;
    font-size: var(--text-small);
    overflow-wrap: anywhere;
  }

  .value {
    padding: var(--space-8) var(--space-12);
    background: var(--color-accent-fill);
    color: var(--color-text);
    /* A mail keeps its lines, and a long one scrolls inside the card. */
    white-space: pre-wrap;
    max-height: 40vh;
    overflow-y: auto;
  }

  .gives {
    color: var(--color-text-soft);
    line-height: 1.5;
  }

  .tag {
    font-size: var(--text-small);
    color: var(--color-text-soft);
  }

  .tag.trusted {
    color: var(--color-success);
  }

  .tag.warned {
    color: var(--color-warning);
  }

  .facts {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: var(--space-8) var(--space-16);
    margin: 0;
    font-size: var(--text-small);
  }

  .facts dt {
    color: var(--color-text-muted);
  }

  .facts dd {
    margin: 0;
    color: var(--color-text-soft);
    overflow-wrap: anywhere;
  }

  .connection-warning {
    font-size: var(--text-small);
    color: var(--color-warning);
    line-height: 1.5;
  }

  .folder,
  .hint {
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  .folder code {
    color: var(--color-text-soft);
  }

  .untrusted {
    font-size: var(--text-small);
    color: var(--color-warning);
  }

  .earlier-id {
    font-size: var(--text-small);
    color: var(--color-text-soft);
  }

  .error {
    font-size: var(--text-small);
    color: var(--color-danger);
  }

  .answers {
    display: flex;
    gap: var(--space-8);
  }

  .answers > :global(*) {
    flex: 1;
  }

  .keys {
    font-size: var(--text-micro);
  }
</style>
