<script lang="ts">
  // `?demo=settings_listening_wayland`: « Écoute et mémoire » in a session
  // with no global shortcut, as the shell reports it under Wayland (JAR-152).
  import SettingsDemo from "./SettingsDemo.svelte";
</script>

<SettingsDemo section="listening" stream="shortcuts_unavailable" />
