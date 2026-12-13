<script lang="ts">
  // The whole answer in a large panel, in the popups' frame: the request
  // above it, every line of the text readable and scrolling, closed by its
  // button or Escape. Plain text, its Markdown marks hidden (`shownText`).
  import { shownText } from "../../stores/answer";
  import { AT_REST } from "../../popups/motion";
  import PopupFrame from "../../popups/PopupFrame.svelte";
  import { texts } from "../../texts";

  let {
    request,
    text,
    onclose,
  }: {
    /** What the user asked, or `null` for a message of Jarvis's own. */
    request: string | null;
    /** The answer as the core wrote it. */
    text: string;
    onclose: () => void;
  } = $props();
</script>

<PopupFrame
  placement="center"
  title={texts.answer.region}
  subtitle={request === null ? undefined : `« ${request} »`}
  motion={AT_REST}
  {onclose}
>
  <p class="text-answer whole">{shownText(text)}</p>
</PopupFrame>

<style>
  .whole {
    margin: 0;
    max-width: 72ch;
    white-space: pre-line;
    overflow-wrap: anywhere;
  }
</style>
