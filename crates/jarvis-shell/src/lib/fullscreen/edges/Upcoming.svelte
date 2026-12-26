<script lang="ts">
  // What comes next, under the header's date: its time, with the day when it
  // is not today, then its title, on one line. The title is shown as it is.
  // A time that has passed shows nothing.
  import type { Lang } from "../../protocol/Lang";
  import type { UpcomingItem } from "../../protocol/UpcomingItem";
  import { texts } from "../../texts";
  import { formatUpcoming } from "./clock";

  let {
    next,
    now,
    lang,
  }: {
    /** The nearest item; `null` when nothing is to come or the line is hidden. */
    next: UpcomingItem | null;
    /** The header's time. */
    now: number;
    /** Jarvis's language, for the day. */
    lang: Lang;
  } = $props();

  const shown = $derived(next !== null && next.atMs > now ? next : null);
</script>

{#if shown !== null}
  <p class="upcoming">
    <span class="visually-hidden">{texts.upcoming.label}{" "}</span>
    <span class="when num">{formatUpcoming(shown.atMs, now, lang)}</span>
    <span class="title">{shown.title}</span>
  </p>
{/if}

<style>
  .upcoming {
    display: flex;
    gap: var(--space-10);
    max-width: 100%;
    margin: var(--space-6) 0 0;
    font-size: var(--text-body);
    line-height: var(--leading-list);
  }

  .when {
    flex: none;
    color: var(--color-text-muted);
  }

  .title {
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
</style>
