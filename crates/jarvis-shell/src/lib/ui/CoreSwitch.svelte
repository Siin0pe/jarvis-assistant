<script lang="ts">
  // A switch that follows the core: it draws `checked`, and a move is put
  // back at once and only asked for.
  import type { ComponentProps } from "svelte";
  import Switch from "./Switch.svelte";

  interface Props extends Omit<ComponentProps<typeof Switch>, "checked" | "onchange"> {
    /** The position, as the core says it. */
    checked: boolean;
    /** The user moved the switch to `on`. */
    onchange: (on: boolean) => void;
  }

  let { checked, onchange, ...rest }: Props = $props();
  let shown = $derived(checked);
</script>

<Switch
  {...rest}
  bind:checked={shown}
  onchange={() => {
    const on = shown;
    shown = checked;
    onchange(on);
  }}
/>
