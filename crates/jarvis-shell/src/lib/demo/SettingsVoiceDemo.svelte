<script lang="ts">
  // `?demo=settings_voice`: « Modèle et voix » while the `voice_settings`
  // stream moves the wake word's sensitivity, turns waking on the name off
  // and on, then cuts the voice and gives it back (JAR-151).
  import SettingsDemo from "./SettingsDemo.svelte";
</script>

<SettingsDemo stream="voice_settings" />
