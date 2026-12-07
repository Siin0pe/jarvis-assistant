<script lang="ts">
  // A setting row holding a switch, for `controls.test.ts`.
  import SettingRow from "../SettingRow.svelte";
  import Switch from "../Switch.svelte";

  let { help }: { help?: string } = $props();
</script>

<SettingRow label="Répondre à voix haute" {help}>
  {#snippet control(id, helpId)}<Switch {id} aria-describedby={helpId} />{/snippet}
</SettingRow>
