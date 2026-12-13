<script lang="ts">
  // « Barre des fonctions »: where the full screen's bar of functions sits
  // (`CoreSettings::functionBar`), on the left, at the top or on the right.
  // The choice is sent whole with `settings.update` at the revision read
  // last, shown until the core reports a newer one, and the settings are
  // read again after it; a refusal leaves the list on what the core holds.
  import type { Send } from "../bridge/send";
  import type { CommandOutcome } from "../protocol/CommandOutcome";
  import type { CoreSettings } from "../protocol/CoreSettings";
  import type { FunctionBar } from "../protocol/FunctionBar";
  import type { HudState } from "../stores/hud";
  import { texts } from "../texts";
  import Select, { type SelectOption } from "../ui/Select.svelte";
  import SettingRow from "../ui/SettingRow.svelte";
  import { newest } from "./revision";

  let { hud, send }: { hud: HudState; send: Send } = $props();

  const SIDES: readonly FunctionBar[] = ["left", "top", "right"];
  const options: SelectOption<FunctionBar>[] = SIDES.map((side) => ({
    value: side,
    label: texts.functionBar.sides[side],
  }));

  let read: CoreSettings | null = $state(null);
  let failed = $state(false);
  /** The side sent and accepted, shown until the core reports a newer revision. */
  let asked: { side: FunctionBar; revision: number } | null = $state(null);
  let busy = $state(false);
  let problem: string | null = $state(null);

  const core = $derived(newest(read, hud.settings));
  const side = $derived.by(() => {
    if (core === null) return null;
    return asked !== null && core.revision <= asked.revision ? asked.side : core.functionBar;
  });
  let value = $derived(side ?? "left");

  async function load(): Promise<void> {
    try {
      const outcome = await send({ type: "settings.get" });
      if (outcome.status === "settings") read = outcome.settings;
      else failed = read === null;
    } catch {
      failed = read === null;
    }
  }

  async function choose(chosen: FunctionBar): Promise<void> {
    const base = core;
    if (base === null || side === null || chosen === side) return;
    busy = true;
    problem = null;
    let outcome: CommandOutcome;
    try {
      outcome = await send({ type: "settings.update", settings: { ...base, functionBar: chosen } });
    } catch {
      outcome = { status: "rejected", error: { code: "unavailable", command: "settings.update" } };
      problem = texts.functionBar.refused.unreachable;
    }
    busy = false;
    if (outcome.status === "accepted") {
      asked = { side: chosen, revision: base.revision };
      void load();
      return;
    }
    if (outcome.status === "rejected" && outcome.error.code === "conflict") {
      problem = texts.functionBar.refused.conflict;
      void load();
    } else {
      problem ??= texts.functionBar.refused.other;
    }
    value = side;
  }

  void load();
</script>

<SettingRow
  label={texts.functionBar.title}
  help={problem ?? (failed && core === null ? texts.functionBar.unknown : undefined)}
>
  {#snippet control(id, helpId)}
    <Select
      {id}
      aria-describedby={helpId}
      {options}
      bind:value
      invalid={problem !== null}
      disabled={core === null}
      aria-disabled={busy || undefined}
      onchange={(event) => {
        if (!busy) void choose(event.currentTarget.value as FunctionBar);
      }}
    />
  {/snippet}
</SettingRow>
