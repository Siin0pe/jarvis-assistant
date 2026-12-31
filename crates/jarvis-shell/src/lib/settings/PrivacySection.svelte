<script lang="ts">
  // « Confidentialité »: the screens that erase memories and conversations,
  // Jarvis's folders opened in the system's file manager (`folder.open`),
  // and the folders Jarvis may not touch, read from `permission.settings`.
  // Every change sends the settings whole with `permission.update`, on the
  // core's revision, and the core decides: a refusal leaves the page as the
  // core has it. Opened for the folders (`folders`, a function's window
  // asking for them, or a folder's deletion the core refused), it scrolls to
  // them once they are drawn.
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
  import PermissionFolders from "./PermissionFolders.svelte";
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
  /** The last change's outcome, read by a screen reader. */
  let notice: { text: Sentence; problem: boolean } | null = $state(null);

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
  async function update(change: (current: PermissionSettings) => PermissionSettings, done: Sentence): Promise<boolean> {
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
        return refuse(() => texts.permissions.refused.unreachable);
      }
      if (outcome.status !== "rejected") {
        loaded = { kind: "ready", settings: accepted(next), dataFolder };
        notice = { text: done, problem: false };
        return true;
      }
      // A conflict: the core's settings changed meanwhile. The controls
      // wait for them, and say so only once they are shown.
      if (outcome.error.code === "conflict" && (await load())) {
        notice = { text: () => texts.permissions.refused.conflict, problem: true };
        return false;
      }
      return refuse(() => refusalText(outcome.error));
    } finally {
      busy = false;
    }
  }

  /** Leaves the page as the core has it, and says why nothing changed. */
  function refuse(text: Sentence): false {
    notice = { text, problem: true };
    return false;
  }

  function forbid(folder: string): Promise<boolean> {
    return update((s) => withForbidden(s, folder), () => texts.permissions.forbiddenAdded(folder));
  }

  function allow(index: number, folder: string): Promise<boolean> {
    return update((s) => withoutForbidden(s, index), () => texts.permissions.forbiddenRemoved(folder));
  }

  function allowDeletion(on: boolean): void {
    void update(
      (s) => withFolderDeletion(s, on),
      () => (on ? texts.permissions.folderDeletionOn : texts.permissions.folderDeletionOff),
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
    <h2 id="{id}-erase" class="text-heading">{texts.privacy.eraseTitle}</h2>
    <ul>
      <li class="row">
        <span id="{id}-memories">{texts.privacy.memories}</span>
        <Button size="compact" aria-describedby="{id}-memories" onclick={() => nav.open({ name: "settings", section: "listening" })}>
          {texts.privacy.open}
        </Button>
      </li>
      <li class="row">
        <span id="{id}-conversations">{texts.privacy.conversations}</span>
        <Button size="compact" aria-describedby="{id}-conversations" onclick={() => nav.open({ name: "history" })}>
          {texts.privacy.open}
        </Button>
      </li>
    </ul>
  </section>

  <section aria-labelledby="{id}-folders">
    <h2 id="{id}-folders" class="text-heading">{texts.privacy.foldersTitle}</h2>
    <ul>
      <li class="row">
        <span id="{id}-data">{texts.privacy.dataFolder}</span>
        <Button size="compact" aria-describedby="{id}-data" onclick={() => void open("data")}>{texts.privacy.open}</Button>
      </li>
      <li class="row">
        <span id="{id}-logs">{texts.privacy.logs}</span>
        <Button size="compact" aria-describedby="{id}-logs" onclick={() => void open("logs")}>{texts.privacy.open}</Button>
      </li>
    </ul>
    {#if folderFailed}
      <p class="problem" role="alert">{texts.privacy.openFailed}</p>
    {/if}
  </section>

  <div class="access" bind:this={access} aria-busy={loaded.kind === "loading" || busy}>
    {#if loaded.kind === "loading"}
      <p class="note" role="status">{texts.permissions.loading}</p>
    {:else if loaded.kind === "failed"}
      <p class="note problem" role="alert">{texts.permissions.loadFailed}</p>
      <Button onclick={() => void load()}>{texts.permissions.retry}</Button>
    {:else}
      <PermissionFolders
        settings={loaded.settings}
        dataFolder={loaded.dataFolder}
        {busy}
        onforbid={forbid}
        onallow={allow}
        ondeletion={allowDeletion}
      />
    {/if}
    <div role="status">
      {#if notice !== null}
        <p class="note" class:problem={notice.problem}>{notice.text()}</p>
      {/if}
    </div>
  </div>

  {#if credits.length > 0}
    <section aria-labelledby="{id}-data-used">
      <h2 id="{id}-data-used" class="text-heading">{texts.privacy.dataUsedTitle}</h2>
      <ul>
        {#each credits as credit (credit.id)}
          <li class="row">
            <span>{localized(credit.name, language())}</span>
            <a
              href={credit.url}
              target="_blank"
              rel="noreferrer"
              onclick={externalClick(credit.url)}
              onauxclick={externalClick(credit.url)}>{localized(credit.text, language())}</a
            >
          </li>
        {/each}
      </ul>
    </section>
  {/if}
</div>

<style>
  .page {
    display: flex;
    flex-direction: column;
    gap: var(--space-32);
    max-width: 560px;
  }

  h2 {
    margin: 0;
  }

  ul {
    list-style: none;
    margin: var(--space-12) 0 0;
    padding: 0;
  }

  .row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: var(--space-16);
    align-items: center;
    padding: var(--space-8) 0;
    border-top: var(--stroke-hairline) solid var(--color-line-faint);
    font-size: var(--text-body);
  }

  .row:last-child {
    border-bottom: var(--stroke-hairline) solid var(--color-line-faint);
  }

  .problem {
    margin: var(--space-12) 0 0;
    font-size: var(--text-small);
    color: var(--color-danger);
  }

  .note {
    margin: var(--space-16) 0 0;
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  .note.problem {
    color: var(--color-danger);
  }
</style>
