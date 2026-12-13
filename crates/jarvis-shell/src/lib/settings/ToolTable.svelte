<script lang="ts">
  // A plugin's tools (mockup `Plugins`, « Outils »): each by its name, what
  // it does (read, change, delete), and its permission. A choice is sent
  // at once; the buttons show what the core holds. « Toujours » is not
  // offered on a tool that asks for confirmation (ADR-0007).
  import type { PermissionSettings } from "../protocol/PermissionSettings";
  import type { ToolPolicy } from "../protocol/ToolPolicy";
  import { texts } from "../texts";
  import type { ToolLevel } from "../texts/plugins";
  import Button from "../ui/Button.svelte";
  import { LEVELS, offers, toolLines } from "./tools";

  let {
    tools,
    settings,
    permissionsFailed,
    busy,
    notice,
    onlevel,
    onallask,
    onretry,
  }: {
    tools: ToolPolicy[];
    settings: PermissionSettings | null;
    permissionsFailed: boolean;
    busy: boolean;
    notice: { text: string; problem: boolean } | null;
    onlevel: (policy: ToolPolicy, wanted: ToolLevel) => void;
    onallask: (policies: ToolPolicy[]) => void;
    onretry: () => void;
  } = $props();

  const lines = $derived(settings === null ? [] : toolLines(settings, tools));
</script>

{#if tools.length === 0}
  <p class="note">{texts.functions.noTools}</p>
{:else if settings === null}
  {#if permissionsFailed}
    <p class="note problem" role="alert">{texts.functions.permissionsFailed}</p>
    <Button onclick={onretry}>{texts.functions.retry}</Button>
  {:else}
    <p class="note" role="status">{texts.permissions.loading}</p>
  {/if}
{:else}
  <table>
    <thead>
      <tr>
        <th scope="col">{texts.functions.table.tool}</th>
        <th scope="col">{texts.functions.table.permission}</th>
      </tr>
    </thead>
    <tbody>
      {#each lines as line (line.policy.name)}
        <tr>
          <td>
            <span class="title">{line.title}</span>
            <span class="tag" class:risk={line.risk !== "read"}>{line.riskText}</span>
          </td>
          <td>
            <div class="levels" role="group" aria-label={line.title}>
              {#each LEVELS as wanted (wanted)}
                {#if offers(settings, line.policy, wanted)}
                  <button
                    type="button"
                    class={wanted}
                    aria-pressed={line.level === wanted}
                    aria-disabled={busy}
                    onclick={() => {
                      if (!busy && line.level !== wanted) onlevel(line.policy, wanted);
                    }}
                  >
                    {texts.functions.levels[wanted]}
                  </button>
                {/if}
              {/each}
            </div>
          </td>
        </tr>
      {/each}
    </tbody>
  </table>
  <div class="foot">
    <Button
      size="compact"
      aria-disabled={busy}
      onclick={() => {
        if (!busy) onallask(tools);
      }}
    >
      {texts.functions.allAsk}
    </Button>
  </div>
{/if}
<div role="status">
  {#if notice !== null}
    <p class="note" class:problem={notice.problem}>{notice.text}</p>
  {/if}
</div>

<style>
  table {
    width: 100%;
    border-collapse: collapse;
  }

  th {
    padding: var(--space-12) var(--space-8) var(--space-8);
    font-size: var(--text-caption);
    font-weight: var(--weight-medium);
    color: var(--color-text-muted);
    text-align: left;
  }

  td {
    padding: var(--space-10) var(--space-8);
    border-top: var(--stroke-hairline) solid var(--color-line-faint);
    font-size: var(--text-body);
    vertical-align: middle;
  }

  td:last-child {
    text-align: right;
  }

  .tag {
    display: inline-block;
    margin-left: var(--space-6);
    padding: 1px var(--space-6);
    border-radius: var(--radius);
    background: var(--color-surface-raised);
    font-size: var(--text-micro);
    color: var(--color-text-muted);
  }

  .tag.risk {
    color: var(--color-warning);
  }

  .levels {
    display: inline-flex;
    border: var(--stroke-hairline) solid var(--color-line);
    border-radius: var(--radius);
    overflow: hidden;
  }

  .levels button {
    min-height: var(--target-compact);
    padding: var(--space-6) var(--space-10);
    font: inherit;
    font-size: var(--text-caption);
    color: var(--color-text-muted);
    background: transparent;
    border: 0;
    cursor: pointer;
  }

  .levels button + button {
    border-left: var(--stroke-hairline) solid var(--color-line-faint);
  }

  .levels button[aria-pressed="true"] {
    background: var(--color-surface-raised);
    color: var(--color-text);
  }

  .levels button.always[aria-pressed="true"] {
    color: var(--color-success);
  }

  .levels button.never[aria-pressed="true"] {
    color: var(--color-danger);
  }

  .levels button[aria-disabled="true"] {
    cursor: default;
    opacity: var(--opacity-disabled);
  }

  .foot {
    display: flex;
    justify-content: flex-end;
    margin-top: var(--space-14);
  }

  .note {
    margin: var(--space-16) 0 var(--space-8);
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  .problem {
    color: var(--color-danger);
  }
</style>
