<script lang="ts">
  // `?demo=settings_context&t=<ms>`: « Modèle » scrolled to « Contexte », in
  // the light theme the `theme_switch` stream holds from 1 s to 4 s.
  import SettingsDemo from "./SettingsDemo.svelte";
</script>

<SettingsDemo section="model" stream="theme_switch" scrollTo=".context-size" />
