<script lang="ts">
  // « Icônes des fonctions »: where the full screen's bar of functions sits
  // (`CoreSettings::functionBar`), on the left, at the top or on the right.
  // It is a choice of « Affichage », sent and refused as the others are.
  import type { FunctionBar } from "../protocol/FunctionBar";
  import { texts } from "../texts";
  import Row from "../ui/Row.svelte";
  import Segmented from "../ui/Segmented.svelte";
  import type { DisplayChoice } from "./display.svelte";

  let { choice }: { choice: DisplayChoice } = $props();

  const SIDES: readonly FunctionBar[] = ["left", "top", "right"];
  const options = $derived(SIDES.map((side) => ({ value: side, label: texts.functionBar.sides[side] })));
  const side = $derived(choice.settings?.functionBar ?? null);
  const problem = $derived(choice.problem?.field === "functionBar" ? choice.problem.text : null);
</script>

<Row title={texts.functionBar.title} status={problem} problem>
  {#snippet actions(titleId)}
    <Segmented
      labelledby={titleId}
      {options}
      value={side}
      disabled={side === null || choice.busy}
      onchoose={(chosen) => void choice.place("functionBar", { functionBar: chosen })}
    />
  {/snippet}
</Row>
