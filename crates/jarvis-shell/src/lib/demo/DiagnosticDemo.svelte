<script lang="ts">
  // `?demo=diag`: the bridge's diagnostic page, answered by the outcomes
  // written by Rust instead of the core (JAR-138). Dev only.
  import Diagnostic from "../bridge/Diagnostic.svelte";
  import { demoSend } from "./outcomes";
</script>

<Diagnostic send={demoSend} />
