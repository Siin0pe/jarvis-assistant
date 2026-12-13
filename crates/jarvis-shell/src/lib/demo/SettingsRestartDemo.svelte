<script lang="ts">
  // `?demo=settings_restart&t=<ms>`: « Général » scrolled to « Relancer
  // l'accueil », which neither the mockup nor the top of the
  // section shows. The `theme_switch` stream turns the light theme on at
  // 1 s, so a capture at 2 s is its light state. Dev only.
  import SettingsDemo from "./SettingsDemo.svelte";
</script>

<SettingsDemo section="general" stream="theme_switch" scrollTo=".restart" />
