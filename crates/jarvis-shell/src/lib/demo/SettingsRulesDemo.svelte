<script lang="ts">
  // `?demo=settings_rules`: « Fonctions » on « Fichiers », its tools with the
  // rules on one value of the core's scripted `permission.settings`;
  // `&theme=light` replays the `theme_switch` stream, light from 1 s to 4 s.
  // The page scrolls to the rules: the capture bench cannot.
  import SettingsDemo from "./SettingsDemo.svelte";

  const light = new URLSearchParams(location.search).get("theme") === "light";
</script>

<SettingsDemo
  section="functions"
  plugin="jarvis.files"
  stream={light ? "theme_switch" : "profile_switch"}
  scrollTo=".rules li:last-child"
/>
