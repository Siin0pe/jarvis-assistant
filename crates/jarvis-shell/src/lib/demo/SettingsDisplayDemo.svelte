<script lang="ts">
  // `?demo=settings_display[_<case>]&t=<ms>`: « Affichage » with two screens
  // (`mock::outcomes::display_screens`), in each mode, with the chosen screen
  // unplugged, or with a core that cannot read the screens. The
  // `theme_switch` stream turns the light theme on at 1 s, so a capture at
  // 2 s is its light state. Dev only.
  import type { DisplaySettings } from "../protocol/DisplaySettings";
  import SettingsDemo from "./SettingsDemo.svelte";

  const DEFAULTS: DisplaySettings = { mode: "fullscreen", screen: null, resolution: null, windowSize: null, hiddenHomeLines: [], minimalView: false };
  /** Each case after `settings_display`, by its name. */
  const CASES: Record<string, Partial<DisplaySettings>> = {
    _borderless: { mode: "borderless", screen: "\\\\.\\DISPLAY2", resolution: { width: 1920, height: 1080 } },
    _windowed: { mode: "windowed", windowSize: { width: 1600, height: 900 } },
    _unplugged: { screen: "\\\\.\\DISPLAY3" },
  };

  const asked = (new URLSearchParams(location.search).get("demo") ?? "").replace(/^settings_display/, "");
</script>

<SettingsDemo
  section="display"
  stream="theme_switch"
  display={{ ...DEFAULTS, ...CASES[asked] }}
  without={asked === "_unread" ? ["display.screens"] : []}
/>
