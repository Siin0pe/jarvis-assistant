<script lang="ts">
  // The core's notices, by the orb and on the full screen: a few
  // at most, the newest nearest the orb, the oldest of them folded to one
  // line, a count of the older ones. A notice leaves when the core closes it
  // (`notice.closed`); « Fermer » only asks the core (`notice.dismiss`). A
  // plugin's buttons run its tool (`tool.run`) where `actions` allows it:
  // the full screen, not the orb (`hud_windows.rs`, `may_send`). There too,
  // a downloaded update has its notice, newest, with « Redémarrer et
  // installer » (`update.install`); closed, it stays closed for that version
  // (`update.ts`). The live region reads each new notice aloud; nothing here
  // takes the focus.
  import { untrack } from "svelte";
  import { SvelteMap, SvelteSet } from "svelte/reactivity";
  import type { Send } from "../bridge/send";
  import type { Command } from "../protocol/Command";
  import type { Notice } from "../protocol/Notice";
  import type { NoticeLevel } from "../protocol/NoticeLevel";
  import type { NoticeAction } from "../protocol/NoticeAction";
  import type { UpdateState } from "../protocol/UpdateState";
  import { commandRefusal } from "../settings/updates";
  import Button from "../ui/Button.svelte";
  import { texts } from "../texts";
  import { stackOf } from "./stack";
  import type { Closed } from "../closed";
  import { noticeVersion, storedClosedVersion } from "./update";

  let {
    notices,
    send,
    actions = false,
    update = null,
    closedUpdate = storedClosedVersion,
    onupdateclosed,
  }: {
    /** The open notices, oldest first, as the store keeps them. */
    notices: readonly Notice[];
    /** Sends `notice.dismiss` and the buttons' `tool.run`; without it, no button. */
    send?: Send;
    /** Whether a plugin's buttons, and the update's notice, are shown. */
    actions?: boolean;
    /** The core's last `update.state`; `null` before one. */
    update?: UpdateState | null;
    /** Where the version whose update notice was closed is kept. */
    closedUpdate?: Closed;
    /** Told when the user closes the update's notice. */
    onupdateclosed?: (version: string) => void;
  } = $props();

  /** The version whose notice the user closed, read once at the start. */
  let closed: string | null = $state(untrack(() => closedUpdate).read());
  const updateVersion = $derived(actions && send !== undefined ? noticeVersion(update, closed) : null);
  /** Whether `update.install` waits for the core's answer. */
  let installing = $state(false);
  /** Why the core did not install, or did not answer. */
  let installRefused: string | null = $state(null);

  function closeUpdate(version: string): void {
    closedUpdate.write(version);
    closed = version;
    installRefused = null;
    onupdateclosed?.(version);
  }

  /** Asks the core to restart on the update: once at a time. */
  async function install(): Promise<void> {
    if (send === undefined || installing) return;
    installing = true;
    installRefused = null;
    try {
      const outcome = await send({ type: "update.install" });
      if (outcome.status === "rejected") installRefused = commandRefusal(outcome.error);
    } catch (e: unknown) {
      console.error("update.install did not reach the core", e);
      installRefused = texts.updates.refused.unreachable;
    } finally {
      installing = false;
    }
  }

  const stack = $derived(stackOf(notices));

  /** The level's word, for a warning or an error only. */
  function levelWord(level: NoticeLevel): string | undefined {
    return level === "warning" || level === "error" ? texts.notices.level[level] : undefined;
  }
  /** The folded notice the user opened, by id. */
  let unfolded: string | null = $state(null);

  /** Notices with a command on its way: their buttons wait for the answer. */
  const pending = new SvelteSet<string>();
  /** The code of the core's last refusal, by notice. */
  const refused = new SvelteMap<string, string>();

  /**
   * Sends `command` for `notice`, once at a time: a second click while the
   * core has not answered sends nothing, so a tool never runs twice. The
   * notice stays until the core closes it; a refusal is shown on it.
   */
  async function ask(notice: Notice, command: Command): Promise<void> {
    if (send === undefined || pending.has(notice.id)) return;
    pending.add(notice.id);
    refused.delete(notice.id);
    try {
      const outcome = await send(command);
      if (outcome.status === "rejected") refused.set(notice.id, texts.notices.refused);
    } catch (e: unknown) {
      console.error(`${command.type} did not reach the core`, e);
      refused.set(notice.id, texts.notices.unreachable);
    } finally {
      pending.delete(notice.id);
    }
  }

  function dismiss(notice: Notice): void {
    void ask(notice, { type: "notice.dismiss", id: notice.id });
  }

  function run(notice: Notice, action: NoticeAction): void {
    if (notice.pluginId === null) return;
    void ask(notice, {
      type: "tool.run",
      pluginId: notice.pluginId,
      tool: action.tool,
      arguments: action.arguments,
      label: action.label,
    });
  }
</script>

<section class="notices" aria-label={texts.notices.region} aria-live="polite">
  {#if stack.hidden > 0}
    <p class="more text-caption">{texts.notices.more(stack.hidden)}</p>
  {/if}
  {#if stack.folded !== null}
    {@const notice = stack.folded}
    {@const open = unfolded === notice.id}
    {@render item(notice, !open)}
  {/if}
  {#each stack.open as notice (notice.id)}
    {@render item(notice, false)}
  {/each}
  {#if updateVersion !== null}
    {@const version = updateVersion}
    {@const title = texts.updates.readyTitle(version)}
    <article class="notice update">
      <p class="text">{title}</p>
      <div class="actions">
        <Button size="compact" aria-disabled={installing} onclick={() => void install()}>
          {installing ? texts.updates.installing : texts.updates.install}
        </Button>
      </div>
      {#if installRefused !== null}
        <p class="refused">{installRefused}</p>
      {/if}
      <button
        type="button"
        class="dismiss"
        aria-disabled={installing}
        aria-label={texts.notices.dismiss(title)}
        onclick={() => {
          if (!installing) closeUpdate(version);
        }}
      >
        <span aria-hidden="true">×</span>
      </button>
    </article>
  {/if}
</section>

{#snippet item(notice: Notice, folded: boolean)}
  {@const word = levelWord(notice.level)}
  <article class="notice {notice.level}" class:folded>
    {#if word !== undefined}<p class="level">{word}</p>{/if}
    {#if folded}
      <button
        type="button"
        class="unfold"
        title={texts.notices.unfold}
        onclick={() => (unfolded = notice.id)}
      >
        {notice.text}
      </button>
    {:else}
      <p class="text">{notice.text}</p>
      {#if actions && send !== undefined && notice.pluginId !== null && notice.actions.length > 0}
        <div class="actions">
          <!-- By position: a plugin may give two buttons one label. -->
          {#each notice.actions as action, i (i)}
            <Button size="compact" aria-disabled={pending.has(notice.id)} onclick={() => run(notice, action)}>
              {action.label}
            </Button>
          {/each}
        </div>
      {/if}
    {/if}
    {#if refused.has(notice.id)}
      <p class="refused">{refused.get(notice.id)}</p>
    {/if}
    {#if send !== undefined}
      <button
        type="button"
        class="dismiss"
        aria-disabled={pending.has(notice.id)}
        aria-label={texts.notices.dismiss(notice.text)}
        onclick={() => dismiss(notice)}
      >
        <span aria-hidden="true">×</span>
      </button>
    {/if}
  </article>
{/snippet}

<style>
  .notices {
    /* The full screen narrows it, to leave its core's column clear. */
    width: var(--notices-width, 340px);
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
  }

  .more {
    margin: 0;
    align-self: flex-end;
    padding: var(--space-4) var(--space-8);
    background: var(--color-scrim);
    color: var(--color-text-muted);
  }

  /* The card's ground (mockup 02), a line in the level's color on the left. */
  .notice {
    --level: var(--color-accent);
    position: relative;
    box-sizing: border-box;
    padding: var(--space-12) calc(var(--space-12) + var(--target-compact)) var(--space-12) var(--space-16);
    background: var(--color-scrim);
    border: var(--stroke-hairline) solid rgb(var(--color-accent-rgb) / 0.2);
    border-left: 2px solid var(--level);
    animation: up var(--duration-enter) var(--ease-out) both;
  }

  .success {
    --level: var(--color-success);
  }

  .warning {
    --level: var(--color-warning);
  }

  .error {
    --level: var(--color-danger);
  }

  .level {
    margin: 0 0 var(--space-4);
    font-family: var(--font-condensed);
    font-size: var(--text-small);
    letter-spacing: var(--tracking-condensed);
    color: var(--level);
  }

  .text {
    margin: 0;
    font-size: var(--text-small);
    color: var(--color-text);
  }

  .folded {
    padding-top: var(--space-8);
    padding-bottom: var(--space-8);
  }

  .folded .level {
    display: none;
  }

  .unfold {
    display: block;
    width: 100%;
    padding: 0;
    border: 0;
    background: none;
    text-align: left;
    font: inherit;
    font-size: var(--text-small);
    color: var(--color-text-soft);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    cursor: pointer;
  }

  .refused {
    margin: var(--space-8) 0 0;
    font-size: var(--text-small);
    color: var(--color-danger);
  }

  .actions {
    display: flex;
    gap: var(--space-8);
    margin-top: var(--space-8);
  }

  .dismiss {
    position: absolute;
    top: 0;
    right: 0;
    width: var(--target-compact);
    height: var(--target-compact);
    padding: 0;
    border: 0;
    background: none;
    font-size: var(--text-body);
    color: var(--color-text-muted);
    cursor: pointer;
  }

  .dismiss:hover {
    color: var(--color-text);
  }

  .dismiss[aria-disabled="true"] {
    color: var(--color-text-muted);
    cursor: default;
  }

  .folded .dismiss {
    top: 50%;
    transform: translateY(-50%);
  }

  @keyframes up {
    from {
      opacity: 0;
      transform: translateY(14px);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .notice {
      animation: none;
    }
  }
</style>
