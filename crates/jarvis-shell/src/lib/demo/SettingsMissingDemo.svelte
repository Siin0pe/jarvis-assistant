<script lang="ts">
  // `?demo=settings_missing`: « Fonctions » before the plugin host (JAR-7),
  // as the app shows it today: the core refuses `plugin.list`.
  import SettingsDemo from "./SettingsDemo.svelte";
</script>

<SettingsDemo section="functions" without={["plugin.list", "plugin.enable", "plugin.disable"]} />
