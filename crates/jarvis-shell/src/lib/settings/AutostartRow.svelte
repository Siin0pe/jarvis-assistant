<script lang="ts">
  // « Lancer au démarrage » (JAR-189): one switch, whose position is what
  // the system says (`autostart.get`), moved by `autostart.set`. Nothing is
  // kept here: opening the section reads the system again.
  import type { Send } from "../bridge/send";
  import { texts } from "../texts";
  import { askAutostart } from "./autostart";
  import FunctionRow from "./FunctionRow.svelte";

  let { send }: { send: Send } = $props();

  /** The system's state; `null` while unknown. */
  let enabled: boolean | null = $state(null);
  let problem: string | null = $state(null);
  let note: string | null = $state(null);
  let busy = $state(false);

  async function load(): Promise<void> {
    const answer = await askAutostart(send, { type: "autostart.get" });
    if (answer.kind === "ready") enabled = answer.autostart.enabled;
    else if (answer.kind === "unavailable") note = texts.autostart.unavailable;
    else problem = texts.autostart.loadFailed;
  }

  async function set(on: boolean): Promise<void> {
    if (busy) return;
    busy = true;
    problem = null;
    const answer = await askAutostart(send, { type: "autostart.set", enabled: on });
    if (answer.kind === "ready") {
      enabled = answer.autostart.enabled;
      if (enabled !== on) problem = texts.autostart.kept;
    } else {
      problem = answer.kind === "unreachable" ? texts.autostart.unreachable : texts.autostart.changeFailed;
      // A change may have partly applied: the switch follows the system.
      const now = await askAutostart(send, { type: "autostart.get" });
      if (now.kind === "ready") enabled = now.autostart.enabled;
    }
    busy = false;
  }

  void load();
</script>

<FunctionRow
  title={texts.autostart.title}
  description={texts.autostart.help}
  status={problem ?? note}
  problem={problem !== null}
  checked={enabled ?? false}
  disabled={enabled === null}
  onchange={(on) => void set(on)}
/>
