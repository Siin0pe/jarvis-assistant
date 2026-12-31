<script lang="ts">
  // The whole answer in a large panel, in PopupFrame: the request
  // above it, every line of the text readable and scrolling, closed by its
  // button or Escape. Plain text, its Markdown marks hidden (`shownText`),
  // then the receipts of what was done.
  import { shownText } from "../../stores/answer";
  import { AT_REST } from "../../popups/motion";
  import PopupFrame from "../../popups/PopupFrame.svelte";
  import type { Lang } from "../../protocol/Lang";
  import type { Receipt } from "../../receipts";
  import { texts } from "../../texts";
  import ReceiptLine from "../../ui/ReceiptLine.svelte";

  let {
    request,
    text,
    lang,
    receipts,
    onclose,
  }: {
    /** What the user asked, or `null` for a message of Jarvis's own. */
    request: string | null;
    /** The answer as the core wrote it. */
    text: string;
    /** The turn's language: the request's, the answer's and the receipts'. */
    lang: Lang | undefined;
    /** What the turn's actions did, or did not. */
    receipts: Receipt[];
    onclose: () => void;
  } = $props();
</script>

<PopupFrame
  placement="center"
  title={texts.answer.region}
  subtitle={request === null ? undefined : texts.quoted(request)}
  subtitleLang={lang}
  motion={AT_REST}
  {onclose}
>
  <p class="whole text-section weight-regular leading-body" {lang}>{shownText(text)}</p>
  {#if receipts.length > 0}
    <ul class="receipts text-body" aria-label={texts.answer.receipts}>
      {#each receipts as receipt (receipt.id)}
        <li><ReceiptLine text={receipt.text} {lang} outcome={receipt.outcome} /></li>
      {/each}
    </ul>
  {/if}
</PopupFrame>

<style>
  .whole {
    margin: 0;
    max-width: var(--width-prose);
    letter-spacing: normal;
    white-space: pre-line;
    overflow-wrap: anywhere;
  }

  .receipts {
    margin: var(--space-16) 0 0;
    padding: 0;
    list-style: none;
    color: var(--color-text-soft);
  }
</style>
