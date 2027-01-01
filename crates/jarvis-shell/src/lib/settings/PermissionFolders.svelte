<script lang="ts" module>
  /** The line a change was refused on. */
  export type RefusedAt = { on: "deletion" } | { on: "add" } | { on: "folder"; folder: string };
</script>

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
  import Message from "../ui/Message.svelte";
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
    /** Why the last change was not taken, and its line. */
    refused: { at: RefusedAt; text: string } | null;
  }

  let { settings, dataFolder, busy, onforbid, onallow, ondeletion, refused }: Props = $props();

  const fieldId = $props.id();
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
  <h2 id="folders-title" class="settings-sec text-body weight-semibold">{texts.permissions.foldersTitle}</h2>

  <Row
    title={texts.permissions.folderDeletion}
    help={texts.permissions.folderDeletionHelp}
    status={refused?.at.on === "deletion" ? refused.text : null}
    problem
  >
    {#snippet control(id, helpId)}
      <CoreSwitch {id} aria-describedby={helpId} checked={settings.folderDeletion} onchange={ondeletion} />
    {/snippet}
  </Row>

  <div bind:this={forbiddenList}>
    {#if settings.forbiddenFolders.length === 0}
      <Row title={texts.permissions.forbiddenEmpty} />
    {:else}
      <ul>
        {#each settings.forbiddenFolders as folder, index (`${index}:${folder}`)}
          <Row
            as="li"
            class="path"
            title={folder}
            help={texts.permissions.forbiddenHelp}
            status={refused?.at.on === "folder" && refused.at.folder === folder ? refused.text : null}
            problem
          >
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
      <!-- The label has its own line: the button sits level with the field. -->
      <label class="hud-field-label" for={fieldId}>{texts.permissions.forbiddenField}</label>
      <TextField
        id={fieldId}
        placeholder={texts.permissions.forbiddenPlaceholder}
        bind:value={typed}
        error={problem ?? undefined}
        autocomplete="off"
        spellcheck={false}
      />
      <Button type="submit" disabled={!canAdd} aria-disabled={busy}>{texts.permissions.forbiddenAdd}</Button>
      <Message tone="error" class="refusal" role="status">{refused?.at.on === "add" ? refused.text : ""}</Message>
    </form>
  </div>

  <ul>
    <Row as="li" class="path" title={dataFolder} help={texts.permissions.dataHelp} />
    {#each settings.protectedFolders as folder, index (`${index}:${folder}`)}
      <Row as="li" class="path" title={folder} help={texts.permissions.protectedHelp} />
    {:else}
      <Row as="li" title={texts.permissions.protectedEmpty} />
    {/each}
  </ul>
</section>

<style>
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }

  .add {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    column-gap: var(--space-16);
    align-items: start;
    padding: var(--space-12) 0;
    border-bottom: var(--stroke-hairline) solid var(--color-line-faint);
  }

  .add label {
    grid-column: 1 / -1;
    margin-bottom: var(--space-4);
  }

  .add :global(.refusal) {
    grid-column: 1 / -1;
    margin: 0;
  }
</style>
