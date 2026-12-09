<script lang="ts">
  // `?demo=settings_updates[&t=<ms>]`: « Mises à jour » while the `updates`
  // stream of `jarvis-protocol` checks, downloads and makes 0.2.0 ready
  // (JAR-159). Commands are answered by `demoSend`; the first snapshot gives
  // the version that runs.
  import SettingsDemo from "./SettingsDemo.svelte";
</script>

<SettingsDemo section="updates" stream="updates" />
