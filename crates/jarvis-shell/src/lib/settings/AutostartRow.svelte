<script lang="ts">
  // « Lancer au démarrage »: one switch, whose position is what
  // the system says (`autostart.get`), moved by `autostart.set`. Nothing is
  // kept here: opening the section reads the system again. A start entry
  // the system will not read shows no switch at all, never one announced
  // off, and « Réessayer » reads it again. Its help says where the icon sits
  // on this system.
  import type { Send } from "../bridge/send";
  import { currentKeySystem, type KeySystem } from "../platform";
  import { texts } from "../texts";
  import Button from "../ui/Button.svelte";
  import CoreSwitch from "../ui/CoreSwitch.svelte";
  import Row from "../ui/Row.svelte";
  import { askAutostart } from "./autostart";

  let { send, system = currentKeySystem() }: { send: Send; system?: KeySystem } = $props();

  /** The system's state; `null` while unknown. */
  let enabled: boolean | null = $state(null);
  /** What the last reading gave: a switch, or why there is none. */
  let read = $state<"loading" | "ready" | "failed" | "unavailable">("loading");
  /** Which message says what went wrong: its words follow the language. */
  let failure = $state<"loadFailed" | "kept" | "unreachable" | "changeFailed" | null>(null);
  const problem = $derived(failure === null ? null : texts.autostart[failure]);
  const note = $derived(read === "unavailable" ? texts.autostart.unavailable : null);
  let busy = $state(false);

  async function load(): Promise<void> {
    read = "loading";
    failure = null;
    const answer = await askAutostart(send, { type: "autostart.get" });
    if (answer.kind === "ready") {
      enabled = answer.autostart.enabled;
      read = "ready";
    } else if (answer.kind === "unavailable") {
      read = "unavailable";
    } else {
      failure = "loadFailed";
      read = "failed";
    }
  }

  async function set(on: boolean): Promise<void> {
    if (busy) return;
    busy = true;
    failure = null;
    const answer = await askAutostart(send, { type: "autostart.set", enabled: on });
    if (answer.kind === "ready") {
      enabled = answer.autostart.enabled;
      read = "ready";
      if (enabled !== on) failure = "kept";
    } else {
      failure = answer.kind === "unreachable" ? "unreachable" : "changeFailed";
      // A change may have partly applied: the switch follows the system.
      const now = await askAutostart(send, { type: "autostart.get" });
      if (now.kind === "ready") {
        enabled = now.autostart.enabled;
        read = "ready";
      }
    }
    busy = false;
  }

  void load();
</script>

{#snippet toggle(id: string, helpId: string | undefined)}
  <CoreSwitch {id} aria-describedby={helpId} checked={enabled ?? false} onchange={(on) => void set(on)} />
{/snippet}

<div class="autostart">
  <Row
    title={texts.autostart.title}
    help={texts.autostart.help[system]}
    status={problem ?? note}
    problem={problem !== null}
    control={enabled === null ? undefined : toggle}
  />
  {#if read === "failed"}
    <div class="retry">
      <Button size="compact" onclick={() => void load()}>{texts.autostart.retry}</Button>
    </div>
  {/if}
</div>

<style>
  /* The retry sits under the row, on the side of its switch. */
  .retry {
    display: flex;
    justify-content: flex-end;
    margin-top: var(--space-8);
  }
</style>
