<script lang="ts">
  // « Confidentialité »: the screens that erase memories and conversations,
  // Jarvis's folders opened in the system's file manager (`folder.open`),
  // and the folders Jarvis may not touch, read from `permission.settings`.
  // Every change sends the settings whole with `permission.update`, on the
  // core's revision, and the core decides: a refusal leaves the page as the
  // core has it. Opened for the folders (`folders`, a function's window
  // asking for them), it scrolls to them once they are drawn.
  import type { Send } from "../bridge/send";
  import { externalClick } from "../bridge/external";
  import { language } from "../language.svelte";
  import { localized } from "../localized";
  import type { Navigator } from "../nav/navigator.svelte";
  import type { CommandOutcome } from "../protocol/CommandOutcome";
  import type { JarvisFolder } from "../protocol/JarvisFolder";
  import type { PermissionSettings } from "../protocol/PermissionSettings";
  import type { PluginInfo } from "../protocol/PluginInfo";
  import { type Sentence, texts } from "../texts";
  import Button from "../ui/Button.svelte";
  import Row from "../ui/Row.svelte";
  import PermissionFolders, { type RefusedAt } from "./PermissionFolders.svelte";
  import Message from "../ui/Message.svelte";
  import { accepted, refusalText, withFolderDeletion, withForbidden, withoutForbidden } from "./permissions";

  let {
    send,
    nav,
    folders = false,
  }: {
    send: Send;
    nav: Navigator;
    /** Opened for the folders Jarvis may reach: the page scrolls to them. */
    folders?: boolean;
  } = $props();

  const id = $props.id();

  let folderFailed = $state(false);
  let listed = $state<PluginInfo[]>([]);
  /** The credits the functions declare for the data they use. */
  const credits = $derived(
    listed.flatMap((plugin) => {
      const credit = plugin.manifest.home?.credit;
      if (credit === undefined) return [];
      return [
        {
          id: plugin.manifest.plugin.id,
          name: plugin.manifest.plugin.name,
          text: credit.text,
          url: credit.url,
        },
      ];
    }),
  );

  async function open(folder: JarvisFolder): Promise<void> {
    folderFailed = false;
    let accepted = false;
    try {
      accepted = (await send({ type: "folder.open", folder })).status === "accepted";
    } catch {
      accepted = false;
    }
    folderFailed = !accepted;
  }

  type Loaded =
    | { kind: "loading" }
    | { kind: "failed" }
    | { kind: "ready"; settings: PermissionSettings; dataFolder: string };

  let loaded = $state<Loaded>({ kind: "loading" });
  let access: HTMLElement | undefined = $state();
  /** The page scrolled to the folders once: the user's own scroll is theirs. */
  let scrolled = false;

  $effect(() => {
    if (!folders || scrolled || loaded.kind !== "ready" || access === undefined) return;
    scrolled = true;
    access.scrollIntoView({ block: "start" });
  });
  /** A change is on its way to the core: the controls wait for its answer. */
  let busy = $state(false);
  /** The last change's outcome, read by a screen reader; `at` is the line a refusal was made on. */
  let notice: { text: Sentence; problem: boolean; at?: RefusedAt } | null = $state(null);
  /** The refusal its own line says: a folder gone from the list has none left. */
  const onLine = $derived.by(() => {
    if (loaded.kind !== "ready" || notice === null || notice.at === undefined) return null;
    const { at, text } = notice;
    if (at.on === "folder" && !loaded.settings.forbiddenFolders.includes(at.folder)) return null;
    return { at, text: text() };
  });

  /** Reads the core's settings; `false` when they could not be read. */
  async function load(): Promise<boolean> {
    try {
      const outcome = await send({ type: "permission.settings" });
      if (outcome.status !== "permission_settings") throw new Error(outcome.status);
      loaded = { kind: "ready", settings: outcome.settings, dataFolder: outcome.dataFolder };
      return true;
    } catch {
      if (loaded.kind !== "ready") loaded = { kind: "failed" };
      return false;
    }
  }

  /**
   * Sends the settings `change` makes, whole; `true` once the core accepted
   * them, and the page shows them. On a conflict the core's newer settings
   * are read again.
   */
  async function update(
    change: (current: PermissionSettings) => PermissionSettings,
    done: Sentence,
    at: RefusedAt,
  ): Promise<boolean> {
    if (busy || loaded.kind !== "ready") return false;
    const { dataFolder } = loaded;
    const next = change(loaded.settings);
    busy = true;
    notice = null;
    try {
      let outcome: CommandOutcome;
      try {
        outcome = await send({ type: "permission.update", settings: next });
      } catch {
        return refuse(() => texts.permissions.refused.unreachable, at);
      }
      if (outcome.status !== "rejected") {
        loaded = { kind: "ready", settings: accepted(next), dataFolder };
        notice = { text: done, problem: false };
        return true;
      }
      // A conflict: the core's settings changed meanwhile. The controls
      // wait for them, and say so only once they are shown.
      if (outcome.error.code === "conflict" && (await load())) {
        notice = { text: () => texts.permissions.refused.conflict, problem: true, at };
        return false;
      }
      return refuse(() => refusalText(outcome.error), at);
    } finally {
      busy = false;
    }
  }

  /** Leaves the page as the core has it, and says why nothing changed. */
  function refuse(text: Sentence, at: RefusedAt): false {
    notice = { text, problem: true, at };
    return false;
  }

  function forbid(folder: string): Promise<boolean> {
    return update((s) => withForbidden(s, folder), () => texts.permissions.forbiddenAdded(folder), { on: "add" });
  }

  function allow(index: number, folder: string): Promise<boolean> {
    return update((s) => withoutForbidden(s, index), () => texts.permissions.forbiddenRemoved(folder), {
      on: "folder",
      folder,
    });
  }

  function allowDeletion(on: boolean): void {
    void update(
      (s) => withFolderDeletion(s, on),
      () => (on ? texts.permissions.folderDeletionOn : texts.permissions.folderDeletionOff),
      { on: "deletion" },
    );
  }

  async function readPlugins(): Promise<void> {
    try {
      const outcome = await send({ type: "plugin.list" });
      if (outcome.status === "plugins") listed = outcome.plugins;
    } catch {
      // No list: no credit is shown rather than one guessed.
    }
  }

  void load();
  void readPlugins();
</script>

<div class="page">
  <section aria-labelledby="{id}-erase">
    <h2 id="{id}-erase" class="settings-sec text-body weight-semibold">{texts.privacy.eraseTitle}</h2>
    <ul>
      <Row as="li" title={texts.privacy.memories}>
        {#snippet actions(titleId)}
          <Button size="compact" aria-describedby={titleId} onclick={() => nav.open({ name: "settings", section: "listening" })}>{texts.privacy.open}</Button>
        {/snippet}
      </Row>
      <Row as="li" title={texts.privacy.conversations}>
        {#snippet actions(titleId)}
          <Button size="compact" aria-describedby={titleId} onclick={() => nav.open({ name: "history" })}>{texts.privacy.open}</Button>
        {/snippet}
      </Row>
    </ul>
  </section>

  <section aria-labelledby="{id}-folders">
    <h2 id="{id}-folders" class="settings-sec text-body weight-semibold">{texts.privacy.foldersTitle}</h2>
    <ul>
      <Row as="li" title={texts.privacy.dataFolder}>
        {#snippet actions(titleId)}
          <Button size="compact" aria-describedby={titleId} onclick={() => void open("data")}>{texts.privacy.open}</Button>
        {/snippet}
      </Row>
      <Row as="li" title={texts.privacy.logs}>
        {#snippet actions(titleId)}
          <Button size="compact" aria-describedby={titleId} onclick={() => void open("logs")}>{texts.privacy.open}</Button>
        {/snippet}
      </Row>
    </ul>
    {#if folderFailed}
      <Message tone="error" class="privacy-problem" role="alert">{texts.privacy.openFailed}</Message>
    {/if}
  </section>

  <div class="access" bind:this={access} aria-busy={loaded.kind === "loading" || busy}>
    {#if loaded.kind === "loading"}
      <p class="note text-caption" role="status">{texts.permissions.loading}</p>
    {:else if loaded.kind === "failed"}
      <Message tone="error" class="privacy-note" role="alert">{texts.permissions.loadFailed}</Message>
      <Button onclick={() => void load()}>{texts.permissions.retry}</Button>
    {:else}
      <PermissionFolders
        settings={loaded.settings}
        dataFolder={loaded.dataFolder}
        {busy}
        onforbid={forbid}
        onallow={allow}
        ondeletion={allowDeletion}
        refused={onLine}
      />
    {/if}
    <div role="status">
      {#if notice !== null && onLine === null}
        <Message tone={notice.problem ? "error" : "neutral"} class="privacy-note">{notice.text()}</Message>
      {/if}
    </div>
  </div>

  {#if credits.length > 0}
    <section aria-labelledby="{id}-data-used">
      <h2 id="{id}-data-used" class="settings-sec text-body weight-semibold">{texts.privacy.dataUsedTitle}</h2>
      <ul>
        {#each credits as credit (credit.id)}
          <Row as="li" title={localized(credit.name, language())}>
            {#snippet children(titleId)}
              <a
                class="credit text-caption"
                href={credit.url}
                target="_blank"
                rel="noreferrer"
                aria-describedby={titleId}
                onclick={externalClick(credit.url)}
                onauxclick={externalClick(credit.url)}>{localized(credit.text, language())}</a
              >
            {/snippet}
          </Row>
        {/each}
      </ul>
    </section>
  {/if}
</div>

<style>
  section:first-child > h2 {
    margin-top: 0;
  }

  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }

  .credit {
    display: block;
  }

  :global(.privacy-problem) {
    margin: var(--space-12) 0 0;
  }

  .note {
    margin: var(--space-16) 0 0;
    color: var(--color-text-muted);
  }

  :global(.privacy-note) {
    margin: var(--space-16) 0 0;
  }
</style>
