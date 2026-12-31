<script lang="ts">
  // The files of a request, by name, each with its whole path under the
  // pointer. With `onremove`, each is a button that takes it off the request.
  import { fileName } from "../file-name";
  import { texts } from "../texts";
  import Icon from "./Icon.svelte";

  interface Props {
    paths: readonly string[];
    onremove?: (path: string) => void;
    /** The request is on its way: a press does nothing. */
    busy?: boolean;
  }

  let { paths, onremove, busy = false }: Props = $props();
</script>

<ul aria-label={texts.files.attached}>
  {#each paths as path (path)}
    <li title={path}>
      {#if onremove}
        <button
          type="button"
          aria-label={texts.files.remove(fileName(path))}
          aria-disabled={busy}
          onclick={() => {
            if (!busy) onremove(path);
          }}
        >
          <span class="name">{fileName(path)}</span> <span class="cross"><Icon name="close" /></span>
        </button>
      {:else}
        <span class="name">{fileName(path)}</span>
      {/if}
    </li>
  {/each}
</ul>

<style>
  ul {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: var(--space-4) var(--space-8);
    margin: 0;
    padding: 0;
    list-style: none;
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  li {
    display: inline-flex;
    max-width: 260px;
  }

  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .cross {
    flex: none;
    width: var(--icon-small);
    height: var(--icon-small);
  }

  button {
    display: inline-flex;
    align-items: center;
    gap: var(--space-4);
    min-width: 0;
    min-height: var(--target-compact);
    padding: 0 var(--space-8);
    border: var(--stroke-hairline) solid var(--color-line-strong);
    background: var(--color-surface-raised);
    color: var(--color-text);
    font: inherit;
    cursor: pointer;
  }

  button:hover {
    color: var(--color-accent);
  }

  button:focus-visible {
    outline: var(--focus-ring);
  }

  button[aria-disabled="true"] {
    cursor: default;
    opacity: var(--opacity-disabled);
  }
</style>
