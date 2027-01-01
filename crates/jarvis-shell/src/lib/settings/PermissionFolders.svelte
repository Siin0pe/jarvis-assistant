<script lang="ts">
  // The folders of « Confidentialité » (ADR-0240): whether Jarvis may delete
  // one with what it holds (ADR-0239, where a refused deletion brings the
  // user); the ones the user forbids, added and taken off here; the protected
  // ones, asked every time;
  // Jarvis's data folder, always refused. The section sends the changes.
  import { tick } from "svelte";
  import type { PermissionSettings } from "../protocol/PermissionSettings";
  import { texts } from "../texts";
  import Button from "../ui/Button.svelte";
  import CoreSwitch from "../ui/CoreSwitch.svelte";
  import Row from "../ui/Row.svelte";
  import TextField from "../ui/TextField.svelte";
  import { focusAfterRemoval } from "./focus";
  import { folderProblem } from "./permissions";

  interface Props {
    settings: PermissionSettings;
    dataFolder: string;
    /** A change is on its way: the controls wait. */
    busy: boolean;
    /** Forbids `folder`; `true` once the core accepted it. */
    onforbid: (folder: string) => Promise<boolean>;
    /** Takes the forbidden folder at `index` off the list; `true` once accepted. */
    onallow: (index: number, folder: string) => Promise<boolean>;
    /** The user moved the switch of a filled folder's deletion to `on`. */
    ondeletion: (on: boolean) => void;
  }

  let { settings, dataFolder, busy, onforbid, onallow, ondeletion }: Props = $props();

  let typed = $state("");
  let forbiddenList: HTMLElement | undefined = $state();
  const folder = $derived(typed.trim());
  const problem = $derived(folderProblem(settings, folder));
  const canAdd = $derived(folder !== "" && problem === null);

  async function forbid(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    if (busy || !canAdd) return;
    if (await onforbid(folder)) typed = "";
  }

  async function allow(index: number, folder: string): Promise<void> {
    if (!(await onallow(index, folder))) return;
    await tick();
    if (forbiddenList) focusAfterRemoval(forbiddenList, "li button", index, "input");
  }
</script>

<section aria-labelledby="folders-title">
  <h2 id="folders-title" class="text-section">{texts.permissions.foldersTitle}</h2>

  <div class="group">
    <Row title={texts.permissions.folderDeletion} help={texts.permissions.folderDeletionHelp}>
      {#snippet control(id, helpId)}
        <CoreSwitch {id} aria-describedby={helpId} checked={settings.folderDeletion} onchange={ondeletion} />
      {/snippet}
    </Row>
  </div>

  <div class="group" bind:this={forbiddenList}>
    <h3 class="text-body weight-semibold">{texts.permissions.forbiddenTitle}</h3>
    <p class="help text-caption">{texts.permissions.forbiddenHelp}</p>
    {#if settings.forbiddenFolders.length === 0}
      <p class="empty text-caption">{texts.permissions.forbiddenEmpty}</p>
    {:else}
      <ul>
        {#each settings.forbiddenFolders as folder, index (`${index}:${folder}`)}
          <Row as="li" class="path" title={folder}>
            {#snippet actions()}
              <Button size="compact" aria-disabled={busy} aria-label={texts.permissions.removeFolder(folder)} onclick={() => void allow(index, folder)}>
                {texts.permissions.remove}
              </Button>
            {/snippet}
          </Row>
        {/each}
      </ul>
    {/if}
    <form class="add" onsubmit={forbid}>
      <TextField
        label={texts.permissions.forbiddenField}
        placeholder={texts.permissions.forbiddenPlaceholder}
        bind:value={typed}
        error={problem ?? undefined}
        autocomplete="off"
        spellcheck={false}
      />
      <Button type="submit" disabled={!canAdd} aria-disabled={busy}>{texts.permissions.forbiddenAdd}</Button>
    </form>
  </div>

  <div class="group">
    <h3 class="text-body weight-semibold">{texts.permissions.dataTitle}</h3>
    <p class="help text-caption">{texts.permissions.dataHelp}</p>
    <ul>
      <Row as="li" class="path" title={dataFolder} />
    </ul>
  </div>
  <div class="group">
    <h3 class="text-body weight-semibold">{texts.permissions.protectedTitle}</h3>
    <p class="help text-caption">{texts.permissions.protectedHelp}</p>
    {#if settings.protectedFolders.length === 0}
      <p class="empty text-caption">{texts.permissions.protectedEmpty}</p>
    {:else}
      <ul>
        {#each settings.protectedFolders as folder, index (`${index}:${folder}`)}
          <Row as="li" class="path" title={folder} />
        {/each}
      </ul>
    {/if}
  </div>

</section>

<style>
  h2,
  h3 {
    margin: 0;
  }

  h2 + .group {
    margin-top: var(--space-12);
  }

  .group + .group {
    margin-top: var(--space-24);
  }

  .help,
  .empty {
    margin: var(--space-4) 0 var(--space-8);
    color: var(--color-text-muted);
  }

  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }

  .add {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: var(--space-8);
    align-items: start;
    margin-top: var(--space-12);
  }
</style>
