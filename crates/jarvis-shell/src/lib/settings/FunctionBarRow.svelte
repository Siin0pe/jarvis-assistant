<script lang="ts">
  // « Barre des fonctions »: where the full screen's bar of functions sits
  // (`CoreSettings::functionBar`), on the left, at the top or on the right.
  // The choice is sent whole with `settings.update` at the revision read
  // last, shown until the core reports a newer one, and the settings are
  // read again after it; a refusal leaves the list on what the core holds.
  import type { Send } from "../bridge/send";
  import type { FunctionBar } from "../protocol/FunctionBar";
  import type { HudState } from "../stores/hud";
  import { texts } from "../texts";
  import Select, { type SelectOption } from "../ui/Select.svelte";
  import Row from "../ui/Row.svelte";
  import { SettingChoice } from "./choice.svelte";

  let { hud, send }: { hud: HudState; send: Send } = $props();

  const SIDES: readonly FunctionBar[] = ["left", "top", "right"];
  const options: SelectOption<FunctionBar>[] = $derived(
    SIDES.map((side) => ({ value: side, label: texts.functionBar.sides[side] })),
  );

  // The row stays mounted on one core: `send` never changes.
  // svelte-ignore state_referenced_locally (the first value alone is meant)
  const choice = new SettingChoice<"functionBar", FunctionBar>(send,
    () => hud.settings,
    (shown, side) => ({ ...shown, functionBar: side }),
    texts.functionBar.refused,
  );

  const side = $derived(choice.shown?.functionBar ?? null);
  const problem = $derived(choice.problem?.text ?? null);
  let value = $derived(side ?? "left");

  async function choose(chosen: FunctionBar): Promise<void> {
    if (choice.busy || side === null || chosen === side) return;
    await choice.choose("functionBar", chosen);
    value = side ?? "left";
  }

  void choice.load();
</script>

<Row
  title={texts.functionBar.title}
  help={problem ?? (choice.failed && choice.shown === null ? texts.functionBar.unknown : undefined)}
>
  {#snippet control(id, helpId)}
    <Select
      {id}
      aria-describedby={helpId}
      {options}
      bind:value
      invalid={problem !== null}
      disabled={choice.shown === null}
      aria-disabled={choice.busy || undefined}
      onchange={(event) => {
        if (!choice.busy) void choose(event.currentTarget.value as FunctionBar);
      }}
    />
  {/snippet}
</Row>
