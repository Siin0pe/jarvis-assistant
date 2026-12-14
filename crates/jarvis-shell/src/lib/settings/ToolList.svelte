<script lang="ts">
  // A function's tools: each by its name, what it does to the user's data
  // under it (amber when it changes or deletes), and its permission on the
  // right. A choice is sent at once; the buttons show what the core holds,
  // the held one in the theme's accent. The three choices are offered for
  // every tool (ADR-0084). Under a tool, its rules on one of its values,
  // each with « Retirer »; a tool without one shows nothing more
  // (ADR-0109).
  import { tick } from "svelte";
  import type { PermissionSettings } from "../protocol/PermissionSettings";
  import type { ToolPolicy } from "../protocol/ToolPolicy";
  import { texts } from "../texts";
  import type { ToolLevel } from "../texts/plugins";
  import Button from "../ui/Button.svelte";
  import { focusAfterRemoval } from "./focus";
  import { valueRules } from "./permissions";
  import { LEVELS, toolLines } from "./tools";

  let {
    tools,
    settings,
    permissionsFailed,
    busy,
    notice,
    onlevel,
    onallask,
    onremoverule,
    onretry,
  }: {
    tools: ToolPolicy[];
    settings: PermissionSettings | null;
    permissionsFailed: boolean;
    busy: boolean;
    notice: { text: string; problem: boolean } | null;
    onlevel: (policy: ToolPolicy, wanted: ToolLevel) => void;
    onallask: (policies: ToolPolicy[]) => void;
    /** Takes off the rule at `index` of the settings; `true` once the core accepted it. */
    onremoverule: (index: number, value: string) => Promise<boolean>;
    onretry: () => void;
  } = $props();

  const lines = $derived(settings === null ? [] : toolLines(settings, tools));
  let list: HTMLElement | undefined = $state();

  /** Takes the rule off; the focus goes to the rule that took its place, else to the tool's levels. */
  async function removeRule(tool: string, position: number, index: number, value: string): Promise<void> {
    if (busy || !(await onremoverule(index, value))) return;
    await tick();
    const row = [...(list?.querySelectorAll<HTMLElement>("li.tool") ?? [])].find((one) => one.dataset.tool === tool);
    if (row) focusAfterRemoval(row, ".rules button", position, ".levels button[aria-pressed=true]");
  }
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
  <ul class="tools" bind:this={list}>
    {#each lines as line (line.policy.name)}
      {@const rules = valueRules(settings, line.policy.name)}
      <li class="tool" data-tool={line.policy.name}>
        <p class="what">
          <span class="title">{line.title}</span>
          <span class="risk" class:changes={line.risk !== "read"}>{line.riskText}</span>
        </p>
        <div class="levels" role="group" aria-label={line.title}>
          {#each LEVELS as wanted (wanted)}
            <button
              type="button"
              aria-pressed={line.level === wanted}
              aria-disabled={busy}
              onclick={() => {
                if (!busy && line.level !== wanted) onlevel(line.policy, wanted);
              }}
            >
              {texts.functions.levels[wanted]}
            </button>
          {/each}
        </div>
        {#if rules.length > 0}
          <ul class="rules">
            {#each rules as rule, position (`${rule.index}:${rule.text}`)}
              <li>
                <span class="rule">{rule.text}</span>
                <Button
                  size="compact"
                  aria-disabled={busy}
                  aria-label={texts.permissions.removeRule(rule.value)}
                  onclick={() => void removeRule(line.policy.name, position, rule.index, rule.value)}
                >
                  {texts.permissions.remove}
                </Button>
              </li>
            {/each}
          </ul>
        {/if}
      </li>
    {/each}
  </ul>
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
  .tools {
    list-style: none;
    margin: 0;
    padding: 0;
    border-top: var(--stroke-hairline) solid var(--color-line-faint);
  }

  .tool {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: var(--space-16);
    align-items: center;
    padding: var(--space-12) 0;
    border-bottom: var(--stroke-hairline) solid var(--color-line-faint);
  }

  .what {
    margin: 0;
    font-size: var(--text-body);
  }

  .title,
  .risk {
    display: block;
  }

  .risk {
    font-size: var(--text-caption);
    color: var(--color-text-muted);
  }

  .risk.changes {
    color: var(--color-warning);
  }

  /* The tool's rules on one value, under its name and its levels. */
  .rules {
    grid-column: 1 / -1;
    list-style: none;
    margin: 0;
    padding: 0;
  }

  .rules li {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: var(--space-16);
    align-items: center;
    padding: var(--space-4) 0 var(--space-4) var(--space-16);
    border-left: var(--stroke-hairline) solid var(--color-line-faint);
  }

  .rule {
    font-size: var(--text-small);
    color: var(--color-text-soft);
    overflow-wrap: anywhere;
  }

  .levels {
    display: inline-flex;
    border: var(--stroke-hairline) solid var(--color-line);
    border-radius: var(--radius);
  }

  .levels button {
    min-height: var(--target-compact);
    padding: 0 var(--space-14);
    font: inherit;
    font-size: var(--text-small);
    color: var(--color-text-soft);
    background: transparent;
    border: 0;
    cursor: pointer;
  }

  .levels button + button {
    border-left: var(--stroke-hairline) solid var(--color-line-faint);
  }

  .levels button:hover {
    background: var(--color-surface-raised);
  }

  .levels button[aria-pressed="true"] {
    color: var(--color-on-accent);
    font-weight: var(--weight-medium);
    background: var(--color-accent);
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

  @media (max-width: 520px) {
    .tool {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
