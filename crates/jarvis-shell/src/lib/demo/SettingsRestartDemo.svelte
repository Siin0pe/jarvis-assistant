<script lang="ts">
  // `?demo=settings_restart&t=<ms>`: « Fonctions » scrolled to « Relancer
  // l'accueil » (JAR-269), which neither the mockup nor the top of the
  // section shows. The `theme_switch` stream turns the light theme on at
  // 1 s, so a capture at 2 s is its light state. Dev only.
  import SettingsDemo from "./SettingsDemo.svelte";
</script>

<SettingsDemo section="functions" stream="theme_switch" scrollTo=".restart" />
