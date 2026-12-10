<script lang="ts">
  // The buttons of a popup surface (JAR-22, ADR-0067): each is the plugin's
  // tool, sent as `tool.run`, announced and validated like any call. A
  // button pressed keeps the focus and waits for the core's answer
  // (`aria-disabled`, not `disabled`); a refusal is said under them.
  import { SvelteSet } from "svelte/reactivity";
  import type { Send } from "../bridge/send";
  import type { PluginId } from "../protocol/PluginId";
  import type { PopupAction } from "../protocol/PopupAction";
  import { texts } from "../texts";
  import Button from "../ui/Button.svelte";
  import { actionLabel } from "./actions";
  import type { OfficeApp } from "../protocol/OfficeApp";

  interface Props {
    actions: readonly PopupAction[];
    /** The plugin whose tools they run. */
    pluginId: PluginId;
    send: Send;
    /** For `open_in_office`: the application the words name. */
    app?: OfficeApp;
  }

  let { actions, pluginId, send, app }: Props = $props();

  /** The buttons whose command is on its way: a second press sends nothing. */
  const pending = new SvelteSet<number>();
  let refused: string | null = $state(null);

  async function run(index: number, action: PopupAction): Promise<void> {
    if (pending.has(index)) return;
    pending.add(index);
    refused = null;
    try {
      const outcome = await send({
        type: "tool.run",
        pluginId,
        tool: action.tool,
        arguments: action.arguments,
        label: actionLabel(action, app),
      });
      if (outcome.status === "rejected") refused = outcome.error.code;
    } catch {
      refused = "unreachable";
    } finally {
      pending.delete(index);
    }
  }
</script>

{#if actions.length > 0}
  <div class="actions">
    <!-- By position: a plugin may give two buttons one role. -->
    {#each actions as action, index (index)}
      <Button aria-disabled={pending.has(index)} onclick={() => void run(index, action)}>
        {actionLabel(action, app)}
      </Button>
    {/each}
  </div>
{/if}
{#if refused !== null}
  <p class="refused" role="alert">{texts.popups.refused(refused)}</p>
{/if}

<style>
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-8);
  }

  .refused {
    margin: var(--space-8) 0 0;
    font-size: var(--text-caption);
    color: var(--color-danger);
  }
</style>
