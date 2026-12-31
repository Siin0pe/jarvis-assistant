<script lang="ts">
  // The whole answer in a large window, in PopupFrame: the request as its
  // title, the text under it, closed by its cross, Escape or a click outside.
  // Plain text, its Markdown marks hidden (`shownText`), then the receipts of
  // what was done. Its `sources` view puts the pages read in a second column,
  // numbered, and makes each `[n]` of the text a way to its page (`citations.ts`).
  import { externalClick } from "../../bridge/external";
  import PopupFrame from "../../popups/PopupFrame.svelte";
  import { AT_REST } from "../../popups/motion";
  import type { Lang } from "../../protocol/Lang";
  import type { Receipt } from "../../receipts";
  import { shownText } from "../../stores/answer";
  import { texts } from "../../texts";
  import Button from "../../ui/Button.svelte";
  import ReceiptLine from "../../ui/ReceiptLine.svelte";
  import type { Source } from "../panels/sources";
  import { citedParts } from "./citations";

  let {
    view = "answer",
    request,
    text,
    lang,
    receipts,
    sources = [],
    onclose,
  }: {
    view?: "answer" | "sources";
    /** What the user asked, or `null` for a message of Jarvis's own. */
    request: string | null;
    /** The answer as the core wrote it. */
    text: string;
    /** The turn's language: the request's, the answer's and the receipts'. */
    lang: Lang | undefined;
    /** What the turn's actions did, or did not. */
    receipts: Receipt[];
    /** The pages read for the answer. */
    sources?: Source[];
    onclose: () => void;
  } = $props();

  const split = $derived(view === "sources" && sources.length > 0);
  const shown = $derived(shownText(text));
  const parts = $derived(split ? citedParts(shown, sources.length) : [shown]);
  const rows: HTMLElement[] = $state([]);

  /** Puts the focus on a source, which scrolls its column to it. */
  function follow(cite: number): void {
    const row = rows[cite - 1];
    (row?.querySelector("a") ?? row)?.focus();
  }
</script>

{#snippet page(source: Source)}
  {source.title}
  <span class="site text-caption">{source.site}</span>
{/snippet}

{#snippet list()}
  <ol class="sources text-body">
    {#each sources as source, i (i)}
      <li bind:this={rows[i]} tabindex="-1">
        <span class="number" aria-hidden="true">{i + 1}</span>
        <!-- A page's title and address come from outside: text only, and no
             link to this computer or its network (`web-link.ts`). -->
        {#if source.url === null}
          <span class="page">{@render page(source)}</span>
        {:else}
          <a
            class="page"
            href={source.url}
            target="_blank"
            rel="noreferrer"
            onclick={externalClick(source.url)}
            onauxclick={externalClick(source.url)}>{@render page(source)}</a
          >
        {/if}
      </li>
    {/each}
  </ol>
{/snippet}

<PopupFrame
  placement="center"
  title={request ?? texts.answer.region}
  titleLang={request === null ? undefined : lang}
  privacy={split && sources.some((source) => source.url !== null) ? texts.answer.webNote : null}
  aside={split ? { title: texts.answer.sources, content: list } : undefined}
  motion={AT_REST}
  {onclose}
>
  <!-- One line: a newline between the parts would be kept as written. -->
  <p class="whole text-section weight-regular leading-body" {lang}>{#each parts as part, i (i)}{#if typeof part === "number"}<Button variant="quiet" class="cite" aria-label={texts.answer.cite(part, sources[part - 1]?.title ?? "")} onclick={() => follow(part)}>[{part}]</Button>{:else}{part}{/if}{/each}</p>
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

  .sources {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .sources li {
    display: flex;
    align-items: center;
    gap: var(--space-16);
    padding: var(--space-12) 0;
    border-bottom: var(--stroke-hairline) solid var(--color-line-faint);
    overflow-wrap: anywhere;
  }

  /* Never shrunk by a long title: `10` would break in two. */
  .number {
    flex: none;
    align-self: flex-start;
    color: var(--color-text-muted);
  }

  .page {
    min-width: 0;
    color: var(--color-text);
    text-decoration: none;
  }

  a.page:hover,
  a.page:focus-visible {
    text-decoration: underline;
  }

  .site {
    display: block;
    color: var(--color-text-muted);
  }
</style>
