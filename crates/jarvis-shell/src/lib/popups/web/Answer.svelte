<script lang="ts">
  // The left of the web search popup (JAR-161, `PopupWeb.dc.html`): the
  // question, then the answer with its citations in superscript. A citation
  // is a button: pointing at it or focusing it puts its source forward, and
  // pressing it moves the focus to the source, whose link opens the page.
  import { texts } from "../../texts";
  import { citedSource, type AnswerPart, type WebSource } from "./sources";

  interface Props {
    question: string;
    answer: AnswerPart[][];
    sources: readonly WebSource[];
    /** The source put forward, by its number, or `null`. */
    emphasized: number | null;
    /** The pointer or the focus reached or left a citation (`null`). */
    onpoint: (cite: number | null) => void;
    /** A citation was pressed: the owner moves the focus to its source. */
    onfollow: (cite: number) => void;
  }

  let { question, answer, sources, emphasized, onpoint, onfollow }: Props = $props();

  function label(cite: number): string {
    const source = citedSource(sources, cite);
    return source ? texts.popups.web.cite(cite, source.title) : texts.popups.web.unknownCite(cite);
  }
</script>

{#snippet cite(number: number)}
  <sup
    ><button
      type="button"
      class="cite"
      class:on={emphasized === number}
      aria-label={label(number)}
      disabled={citedSource(sources, number) === undefined}
      onpointerenter={() => onpoint(number)}
      onpointerleave={() => onpoint(null)}
      onfocus={() => onpoint(number)}
      onblur={() => onpoint(null)}
      onclick={() => onfollow(number)}>{number}</button
    ></sup
  >
{/snippet}

<p class="question">{question}</p>
<div class="answer">
  {#each answer as paragraph, p (p)}
    <!-- One line: a newline between the parts would add a space before « . ». -->
    <p>{#each paragraph as part, i (i)}{#if "cite" in part}{@render cite(part.cite)}{:else}{part.text}{/if}{/each}</p>
  {/each}
</div>

<style>
  .question {
    margin: 0 0 var(--space-28);
    max-width: 560px;
    font-size: 28px;
    font-weight: var(--weight-medium);
    line-height: 1.25;
    letter-spacing: -0.015em;
    color: var(--color-text-muted);
  }

  .answer {
    display: flex;
    flex-direction: column;
    gap: var(--space-12);
    max-width: 580px;
    font-size: var(--text-heading);
    line-height: 1.6;
  }

  .answer p {
    margin: 0;
    line-height: inherit;
  }

  sup {
    line-height: 0;
  }

  /*
   * The mockup's underlined number, as a button, as narrow as the digit so
   * the text around it keeps its spacing; `::after` widens what the pointer
   * can reach (WCAG 2.5.8's 24 px).
   */
  .cite {
    position: relative;
    padding: 0 1px;
    border: 0;
    border-radius: var(--radius);
    background: none;
    color: var(--color-accent);
    font: inherit;
    font-size: var(--text-caption);
    text-decoration: underline;
    text-underline-offset: 2px;
    cursor: pointer;
    transition:
      background-color var(--duration-switch) var(--ease-fade),
      color var(--duration-switch) var(--ease-fade);
  }

  .cite::after {
    position: absolute;
    inset: -6px -8px;
    content: "";
  }

  .cite.on {
    background: var(--color-accent-fill);
    color: var(--color-text);
  }

  .cite:disabled {
    color: var(--color-text-muted);
    text-decoration: none;
    cursor: default;
  }
</style>
