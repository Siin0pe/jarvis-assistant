<script lang="ts">
  // `?demo=settings_memory_edit`: « Écoute et mémoire » with the first memory
  // being corrected.
  import SettingsDemo from "./SettingsDemo.svelte";
</script>

<SettingsDemo section="listening" stream="rest" press="[data-edit]" />
