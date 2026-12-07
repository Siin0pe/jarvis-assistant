<script lang="ts">
  // `?demo=settings_theme[_<section>]`: a settings section while the
  // `theme_switch` stream of `jarvis-protocol` turns the light theme on at
  // 1 s and off at 4 s (JAR-154); « Fonctions » without a section in the
  // name. Dev only.
  import { DEFAULT_SECTION, SETTINGS_SECTIONS, type SettingsSection } from "../nav/screen";
  import SettingsDemo from "./SettingsDemo.svelte";

  const name = new URLSearchParams(location.search).get("demo") ?? "";
  const asked = name.replace(/^settings_theme_?/, "");
  const section: SettingsSection =
    asked === "" ? "functions" : (SETTINGS_SECTIONS.find((s) => s === asked) ?? DEFAULT_SECTION);
</script>

<SettingsDemo {section} stream="theme_switch" />
