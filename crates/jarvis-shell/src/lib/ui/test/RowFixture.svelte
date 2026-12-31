<script lang="ts">
  // A row holding a switch, or a button, for `controls.test.ts`.
  import CoreSwitch from "../CoreSwitch.svelte";
  import Row from "../Row.svelte";

  let { help, button = false, onchange = () => {} }: { help?: string; button?: boolean; onchange?: (on: boolean) => void } =
    $props();
</script>

{#snippet toggle(id: string, helpId: string | undefined)}
  <CoreSwitch {id} aria-describedby={helpId} checked={false} {onchange} />
{/snippet}

{#snippet open(titleId: string)}
  <button type="button" aria-describedby={titleId}>Ouvrir</button>
{/snippet}

<Row title="Répondre à voix haute" {help} control={button ? undefined : toggle} actions={button ? open : undefined} />
