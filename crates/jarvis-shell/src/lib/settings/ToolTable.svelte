<script lang="ts">
  // A plugin's tools (mockup `Plugins`, « Outils »): each by its name, what
  // it does (read, change, delete), and its permission. A choice is sent
  // at once; the buttons show what the core holds, the held one filled and
  // chamfered in its colour. « Toujours » is not offered on a tool that asks
  // for confirmation (ADR-0007).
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
    padding: var(--space-10) var(--space-8) var(--space-8);
    font-family: var(--font-condensed);
    font-size: var(--text-caption);
    font-weight: var(--weight-medium);
    letter-spacing: var(--tracking-condensed);
    color: var(--color-text-muted);
    text-align: left;
  }

  th:last-child {
    text-align: right;
  }

  td {
    padding: var(--space-10) var(--space-8);
    border-top: var(--stroke-hairline) solid var(--color-line-faint);
    font-size: var(--text-body);
    vertical-align: middle;
  }

  tbody tr:hover td {
    background: var(--color-accent-fill);
  }

  td:last-child {
    text-align: right;
  }

  .title {
    margin-right: var(--space-8);
  }

  .tag {
    display: inline-block;
    padding: 1px var(--space-6);
    border: var(--stroke-hairline) solid var(--color-line-faint);
    font-family: var(--font-condensed);
    font-size: var(--text-micro);
    letter-spacing: var(--tracking-condensed);
    color: var(--color-text-muted);
    white-space: nowrap;
  }

  .tag.risk {
    color: var(--color-warning);
    border-color: currentColor;
  }

  .levels {
    display: inline-flex;
    gap: var(--space-2);
    padding: var(--space-2);
    border: var(--stroke-hairline) solid var(--color-line);
  }

  .levels button {
    position: relative;
    isolation: isolate;
    min-height: var(--target-compact);
    padding: 0 var(--space-12);
    font-family: var(--font-condensed);
    font-size: var(--text-small);
    letter-spacing: var(--tracking-condensed);
    color: var(--color-text-soft);
    background: transparent;
    border: 0;
    cursor: pointer;
  }

  /* The held level is filled and chamfered on `::before`, so the focus
     outline stays whole (see Chip). */
  .levels button::before {
    content: "";
    position: absolute;
    inset: 0;
    z-index: -1;
    clip-path: var(--clip-chamfer-sm);
  }

  .levels button:hover::before {
    background: var(--color-accent-fill);
  }

  .levels button:focus-visible {
    outline-offset: var(--focus-offset-chamfer);
  }

  .levels button[aria-pressed="true"] {
    color: var(--color-on-accent);
    font-weight: var(--weight-semibold);
  }

  .levels button[aria-pressed="true"]::before {
    background: var(--color-accent);
  }

  .levels button.always[aria-pressed="true"]::before {
    background: var(--color-success);
  }

  .levels button.never[aria-pressed="true"]::before {
    background: var(--color-danger);
  }

  .levels button[aria-disabled="true"] {
    cursor: default;
    opacity: var(--opacity-disabled);
  }

  .foot {
    display: flex;
    justify-content: flex-end;
    margin-top: var(--space-16);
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
