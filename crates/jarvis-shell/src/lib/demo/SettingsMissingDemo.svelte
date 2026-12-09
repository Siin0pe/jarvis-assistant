<script lang="ts">
  // `?demo=settings_missing`: « Fonctions » when the core
  // refuses `plugin.list`.
  import SettingsDemo from "./SettingsDemo.svelte";
</script>

<SettingsDemo section="functions" without={["plugin.list", "plugin.enable", "plugin.disable"]} />
