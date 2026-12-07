<script lang="ts">
  // The history's frame (JAR-136): the list, the search and a session's
  // detail come with JAR-156.
  import type { Navigator } from "../nav/navigator.svelte";
  import { texts } from "../texts";
  import Frame from "./Frame.svelte";

  let { nav }: { nav: Navigator } = $props();
</script>

<Frame {nav} label={texts.nav.history} title={texts.nav.history} />
