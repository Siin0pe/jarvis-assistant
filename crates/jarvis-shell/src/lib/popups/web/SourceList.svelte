<script lang="ts">
  // The « Sources » panel's list (JAR-161, `PopupWeb.dc.html`): numbered,
  // each with its title and its site; a page found but not read is greyed
  // and says so. A source's link opens the page in the system's browser
  // (`externalClick`), never in the webview; one whose address is not a web
  // page is shown without a link. The rows come in one after another.
  import { externalClick } from "../../bridge/external";
  import { texts } from "../../texts";
  import type { FrameMotion } from "../motion";
  import { linkOf, type WebSource } from "./sources";

  interface Props {
    sources: readonly WebSource[];
    /** Each row's element id, by its number, so a citation can name it. */
    idOf: (number: number) => string;
    /** The source put forward, by its number, or `null`. */
    emphasized: number | null;
    /** Row `index`'s entry. */
    rowMotion: (index: number) => FrameMotion;
    /** The pointer or the focus reached or left a source (`null`). */
    onpoint: (number: number | null) => void;
  }

  let { sources, idOf, emphasized, rowMotion, onpoint }: Props = $props();
</script>

<ol class="sources">
  {#each sources as source, i (i)}
    {@const number = i + 1}
    {@const href = linkOf(source.url)}
    {@const motion = rowMotion(i)}
    <li style:opacity={motion.opacity} style:transform="translateY({motion.offsetPx}px)">
      {#snippet row()}
        <span class="number" aria-hidden="true">{number}</span>
        <span class="text">
          <span class="title">{source.title}</span>
          <span class="domain">{source.opened ? source.domain : texts.popups.web.notOpened}</span>
        </span>
      {/snippet}
      {#if href}
        <a
          id={idOf(number)}
          class="source"
          class:on={emphasized === number}
          class:unopened={!source.opened}
          {href}
          target="_blank"
          rel="noopener noreferrer"
          onclick={externalClick(href)}
          onauxclick={externalClick(href)}
          onpointerenter={() => onpoint(number)}
          onpointerleave={() => onpoint(null)}
          onfocus={() => onpoint(number)}
          onblur={() => onpoint(null)}>{@render row()}</a
        >
      {:else}
        <div
          id={idOf(number)}
          class="source"
          class:on={emphasized === number}
          class:unopened={!source.opened}
          tabindex="-1"
          title={texts.popups.web.noLink}
        >
          {@render row()}
        </div>
      {/if}
    </li>
  {/each}
</ol>

<style>
  .sources {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    border-top: var(--stroke-hairline) solid var(--color-line-faint);
  }

  li:last-child {
    border-bottom: var(--stroke-hairline) solid var(--color-line-faint);
  }

  .source {
    display: grid;
    grid-template-columns: 28px minmax(0, 1fr);
    gap: var(--space-12);
    padding: var(--space-14) var(--space-8);
    margin: 0 calc(-1 * var(--space-8));
    border-radius: var(--radius);
    color: var(--color-text);
    text-decoration: none;
    transition: background-color var(--duration-switch) var(--ease-fade);
  }

  a.source:hover,
  .source.on {
    background: var(--color-accent-fill);
  }

  .number {
    width: 24px;
    height: 24px;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: var(--radius);
    background: var(--color-bg-glow-center);
    font-size: var(--text-micro);
    font-weight: var(--weight-semibold);
    transition:
      background-color var(--duration-switch) var(--ease-fade),
      color var(--duration-switch) var(--ease-fade);
  }

  .source.on .number {
    background: var(--color-accent);
    color: var(--color-on-accent);
  }

  .title {
    display: block;
    font-size: var(--text-body);
    font-weight: var(--weight-medium);
  }

  .domain {
    display: block;
    margin-top: 3px;
    font-size: var(--text-caption);
    color: var(--color-text-muted);
  }

  /* Found, not read: greyed, as the mockup draws it. */
  .unopened .title {
    font-weight: var(--weight-regular);
    color: var(--color-text-muted);
  }

  .unopened .number {
    background: var(--color-surface);
    color: var(--color-text-muted);
  }
</style>
