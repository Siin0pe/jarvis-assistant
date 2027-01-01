<script lang="ts">
  // The files of a request, by name, each with its whole path under the
  // pointer. With `onremove`, each is framed, with a cross that takes it off
  // the request.
  import { fileName } from "../file-name";
  import { texts } from "../texts";
  import IconButton from "./IconButton.svelte";

  interface Props {
    paths: readonly string[];
    onremove?: (path: string) => void;
    /** The request is on its way: a press does nothing. */
    busy?: boolean;
  }

  let { paths, onremove, busy = false }: Props = $props();
</script>

<ul class="text-caption" aria-label={texts.files.attached}>
  {#each paths as path (path)}
    <li title={path}>
      {#if onremove}
        <span class="chip frame-line">
          <span class="name">{fileName(path)}</span>
          <IconButton
            label={texts.files.remove(fileName(path))}
            icon="close"
            size="small"
            aria-disabled={busy}
            onclick={() => {
              if (!busy) onremove(path);
            }}
          />
        </span>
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
    color: var(--color-text-muted);
  }

  li {
    display: inline-flex;
    max-width: var(--size-chip);
  }

  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .chip {
    display: inline-flex;
    align-items: center;
    min-width: 0;
    padding-left: var(--space-8);
    color: var(--color-text);
  }
</style>
