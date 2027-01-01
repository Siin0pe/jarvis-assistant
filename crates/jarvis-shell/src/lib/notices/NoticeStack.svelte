<script lang="ts">
  // The core's notices, by the orb and on the full screen: a few at most,
  // the newest first, then a count of the older ones. A notice leaves when the
  // core closes it (`notice.closed`); « Fermer » only asks the core
  // (`notice.dismiss`). A plugin's buttons run its tool (`tool.run`) where
  // `actions` allows it: the full screen, not the orb (`hud_windows.rs`,
  // `may_send`). There too, a downloaded update has its notice, first and one
  // of the few, with « Redémarrer et installer » (`update.install`); closed,
  // it stays closed for that version (`update.ts`). The live region reads each
  // new notice aloud; nothing here takes the focus. As a `line` (the
  // settings and the history), only the newest shows, on one row, its level
  // read by a screen reader only.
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
  import Card from "../ui/Card.svelte";
  import IconButton from "../ui/IconButton.svelte";
  import { texts } from "../texts";
  import { NOTICES_SHOWN, stackOf } from "./stack";
  import { noticeVersion, storedClosedVersion, type ClosedVersion } from "./update";

  let {
    notices,
    send,
    actions = false,
    line = false,
    update = null,
    closedUpdate = storedClosedVersion,
    room = NOTICES_SHOWN,
    onopen,
  }: {
    /** The open notices, oldest first, as the store keeps them. */
    notices: readonly Notice[];
    /** Sends `notice.dismiss` and the buttons' `tool.run`; without it, no button. */
    send?: Send;
    /** Whether a plugin's buttons, and the update's notice, are shown. */
    actions?: boolean;
    /** The newest notice alone, on one row. */
    line?: boolean;
    /** The core's last `update.state`; `null` before one. */
    update?: UpdateState | null;
    /** Where the version whose update notice was closed is kept. */
    closedUpdate?: ClosedVersion;
    /** How many messages are shown, the update's among them; the newest notice always is. */
    room?: number;
    /** Told whether any message is open, for the screen to make room. */
    onopen?: (open: boolean) => void;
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

  const stack = $derived(
    stackOf(notices, line ? 1 : Math.max(1, room - (updateVersion === null ? 0 : 1))),
  );
  const open = $derived(notices.length > 0 || updateVersion !== null);
  const newest = $derived(stack.shown[0]?.id);
  let section: HTMLElement | undefined = $state();
  // In a column past its room, the update's notice comes into sight, then the
  // newest message, which wins, a tall one from its first line: again when
  // one arrives and when the column shows again or changes height.
  $effect(() => {
    void newest;
    void updateVersion;
    const region = section;
    const column = region?.parentElement;
    if (!region || !column) return;
    const reveal = (): void => {
      const messages = region.querySelectorAll(".notice:not(.update)");
      for (const card of [region.querySelector(".update"), messages[0]]) {
        card?.scrollIntoView?.({ block: "nearest" });
      }
    };
    reveal();
    const observer = new ResizeObserver(reveal);
    observer.observe(column);
    return () => observer.disconnect();
  });
  $effect(() => onopen?.(open));

  /** The level's word, for a warning or an error only. */
  function levelWord(level: NoticeLevel): string | undefined {
    return level === "warning" || level === "error" ? texts.notices.level[level] : undefined;
  }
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

<section bind:this={section} class={["notices", { line }]} aria-label={texts.notices.region} aria-live="polite">
  {#if updateVersion !== null}
    {@const version = updateVersion}
    {@const title = texts.updates.readyTitle(version)}
    <Card element="article" tone="info" class="notice update">
      <p class="text text-body">{title}</p>
      <div class="actions">
        <Button size="compact" aria-disabled={installing} onclick={() => void install()}>
          {installing ? texts.updates.installing : texts.updates.install}
        </Button>
      </div>
      {#if installRefused !== null}
        <p class="refused text-caption">{installRefused}</p>
      {/if}
      <IconButton
        class="dismiss"
        size="small"
        label={texts.notices.dismiss(title)}
        icon="close"
        aria-disabled={installing}
        onclick={() => {
          if (!installing) closeUpdate(version);
        }}
      />
    </Card>
  {/if}
  {#each stack.shown as notice (notice.id)}
    {@render item(notice)}
  {/each}
  {#if stack.hidden > 0}
    <p class="more text-caption">{texts.notices.more(stack.hidden)}</p>
  {/if}
</section>

{#snippet item(notice: Notice)}
  {@const word = levelWord(notice.level)}
  <Card element="article" tone={line ? undefined : notice.level} class="notice" data-notice={notice.id}>
    {#if word !== undefined}<p class={line ? "visually-hidden" : "level text-caption leading-title"}>{word}</p>{/if}
    <p class="text text-body">{notice.text}</p>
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
    {#if refused.has(notice.id)}
      <p class="refused text-caption">{refused.get(notice.id)}</p>
    {/if}
    {#if send !== undefined && line}
      <Button
        class="dismiss"
        variant="quiet"
        aria-label={texts.notices.dismiss(notice.text)}
        aria-disabled={pending.has(notice.id)}
        onclick={() => dismiss(notice)}
      >
        {texts.popups.close}
      </Button>
    {:else if send !== undefined}
      <IconButton
        class="dismiss"
        size="small"
        label={texts.notices.dismiss(notice.text)}
        icon="close"
        aria-disabled={pending.has(notice.id)}
        onclick={() => dismiss(notice)}
      />
    {/if}
  </Card>
{/snippet}

<style>
  .notices {
    width: var(--width-notice);
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
  }

  .more {
    margin: 0;
    align-self: flex-end;
    color: var(--color-text-muted);
  }

  /* The words keep clear of « Fermer »; the buttons below take the width. */
  .level,
  .text {
    padding-right: var(--space-24);
  }

  .level {
    margin: 0 0 var(--space-4);
    font-family: var(--font-condensed);
    letter-spacing: var(--tracking-condensed);
    color: var(--level);
  }

  .text {
    margin: 0;
    color: var(--color-text);
  }

  .refused {
    margin: var(--space-8) 0 0;
    color: var(--color-danger);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-8);
    margin-top: var(--space-8);
  }

  .notices:not(.line) > :global(.notice > button.dismiss) {
    position: absolute;
    top: 0;
    right: 0;
  }

  .notices.line {
    width: auto;
    max-width: min(var(--width-prose), 100%);
    align-items: flex-end;
  }

  .notices.line > :global(.notice) {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-12);
    padding-right: var(--space-16);
  }

  /* No cross in a corner to keep clear of. */
  .line .text {
    padding-right: 0;
  }

  .line .actions {
    display: contents;
  }

  /* A row of its own, under « Fermer ». */
  .line .refused {
    order: 1;
    flex-basis: 100%;
    margin: 0;
  }
</style>
