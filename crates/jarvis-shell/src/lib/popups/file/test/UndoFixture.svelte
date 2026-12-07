<script lang="ts">
  // The popup while the plugin restores the file, and a button outside it
  // that reports the file restored, as the core will (`file.test.ts`).
  import { AT_REST } from "../../motion";
  import type { FileChange, FileChangeStatus } from "../change";
  import FileChangePopup from "../FileChangePopup.svelte";

  let { change }: { change: FileChange } = $props();
  let status: FileChangeStatus = $state({ kind: "undoing" });
</script>

<button type="button" class="restored" onclick={() => (status = { kind: "undone", atMs: 10_000 })}>restored</button>
<FileChangePopup
  {change}
  {status}
  motion={AT_REST}
  nowMs={10_000}
  openedAtMs={0}
  reducedMotion={false}
  onundo={() => {}}
  onopen={() => {}}
  onclose={() => {}}
/>
