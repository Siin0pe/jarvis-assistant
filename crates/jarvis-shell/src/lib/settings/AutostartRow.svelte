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
  import { askAutostart } from "./autostart";
  import SwitchRow from "./SwitchRow.svelte";

  let { send, system = currentKeySystem() }: { send: Send; system?: KeySystem } = $props();

  /** The system's state; `null` while unknown. */
  let enabled: boolean | null = $state(null);
  /** What the last reading gave: a switch, or why there is none. */
  let read = $state<"loading" | "ready" | "failed" | "unavailable">("loading");
  let problem: string | null = $state(null);
  let note: string | null = $state(null);
  let busy = $state(false);

  async function load(): Promise<void> {
    read = "loading";
    problem = null;
    note = null;
    const answer = await askAutostart(send, { type: "autostart.get" });
    if (answer.kind === "ready") {
      enabled = answer.autostart.enabled;
      read = "ready";
    } else if (answer.kind === "unavailable") {
      note = texts.autostart.unavailable;
      read = "unavailable";
    } else {
      problem = texts.autostart.loadFailed;
      read = "failed";
    }
  }

  async function set(on: boolean): Promise<void> {
    if (busy) return;
    busy = true;
    problem = null;
    const answer = await askAutostart(send, { type: "autostart.set", enabled: on });
    if (answer.kind === "ready") {
      enabled = answer.autostart.enabled;
      read = "ready";
      if (enabled !== on) problem = texts.autostart.kept;
    } else {
      problem = answer.kind === "unreachable" ? texts.autostart.unreachable : texts.autostart.changeFailed;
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

<div class="autostart">
  <SwitchRow
    title={texts.autostart.title}
    description={texts.autostart.help[system]}
    status={problem ?? note}
    problem={problem !== null}
    checked={enabled ?? false}
    disabled={enabled === null}
    showSwitch={enabled !== null}
    onchange={(on) => void set(on)}
  />
  {#if read === "failed"}
    <div class="retry">
      <Button size="compact" onclick={() => void load()}>{texts.autostart.retry}</Button>
    </div>
  {/if}
</div>

<style>
  /* The retry sits under the row's text, not in the switch's column. */
  .retry {
    display: flex;
    justify-content: flex-end;
    margin-top: var(--space-8);
  }
</style>
