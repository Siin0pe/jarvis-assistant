<script lang="ts">
  // The history's left column (mockup `Historique`): the search, then the
  // conversations by day with their time; the next page loads when the end
  // of the list comes into view.
  import { focusOnMount } from "../nav/focus";
  import type { SessionId } from "../protocol/SessionId";
  import { texts } from "../texts";
  import TextField from "../ui/TextField.svelte";
  import { groupByDay, timeLabel } from "./days";
  import type { HistoryList, ListFailure } from "./list.svelte";

  let {
    list,
    nowMs,
    selected,
    onselect,
  }: {
    list: HistoryList;
    /** Now, to tell today and yesterday. */
    nowMs: number;
    /** The conversation open. */
    selected: SessionId | null;
    onselect: (id: SessionId) => void;
  } = $props();

  const scopeId = $props.id();
  let text = $state("");
  let scroller: HTMLElement | undefined = $state();
  let end: HTMLElement | undefined = $state();

  const groups = $derived(groupByDay(list.sessions, (s) => s.updatedAtMs, nowMs));
  const busy = $derived(list.loading || list.loadingMore);

  // The end of the list in view (or within half a screen of it) asks for
  // the next page; `more` does nothing while a page is on its way.
  $effect(() => {
    if (scroller === undefined || end === undefined) return;
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting)) void list.more();
      },
      { root: scroller, rootMargin: "0px 0px 50% 0px" },
    );
    observer.observe(end);
    return () => observer.disconnect();
  });

  // A page added while the end is still in view asks for the next one: the
  // observer reports a change of visibility only.
  $effect(() => {
    void list.sessions.length;
    if (scroller === undefined || end === undefined || list.loadingMore || list.next === null) return;
    const bottom = scroller.getBoundingClientRect().bottom + scroller.clientHeight / 2;
    if (end.getBoundingClientRect().top <= bottom) void list.more();
  });

  function message(failure: ListFailure): string {
    return failure === "unavailable" ? texts.history.unavailable : texts.history.failed;
  }
</script>

<div class="search">
  <TextField
    type="search"
    label={texts.history.search}
    placeholder={texts.history.searchPlaceholder}
    aria-describedby={scopeId}
    autocomplete="off"
    spellcheck="false"
    bind:value={text}
    oninput={() => void list.search(text)}
    {@attach focusOnMount}
  />
  <p id={scopeId} class="scope">{texts.history.searchScope}</p>
</div>

<div class="conversations" bind:this={scroller} aria-busy={busy} data-history-list>
  {#if list.loading}
    <p class="note" role="status">{texts.history.loading}</p>
  {:else if list.failure !== null}
    <div class="note" role="alert">
      <p>{message(list.failure)}</p>
      <button type="button" class="retry" onclick={() => void list.search(text)}>{texts.history.retry}</button>
    </div>
  {:else if list.sessions.length === 0}
    <p class="note" role="status">
      {list.query === null ? texts.history.empty : texts.history.noMatch(list.query)}
    </p>
  {:else}
    {#each groups as group (group.key)}
      <h2>{group.label}</h2>
      <ul>
        {#each group.items as session (session.id)}
          <li>
            <button
              type="button"
              class="conversation"
              aria-current={session.id === selected ? "true" : undefined}
              onclick={() => onselect(session.id)}
            >
              <span class="preview">{session.preview || texts.history.untitled}</span>
              <span class="time">{timeLabel(session.updatedAtMs)}</span>
            </button>
          </li>
        {/each}
      </ul>
    {/each}
    {#if list.loadingMore}
      <p class="note" role="status">{texts.history.loadingMore}</p>
    {:else if list.moreFailure !== null}
      <div class="note" role="alert">
        <p>{texts.history.moreFailed}</p>
        <button type="button" class="retry" onclick={() => void list.more()}>{texts.history.retry}</button>
      </div>
    {/if}
  {/if}
  <div class="end" bind:this={end}></div>
</div>

<style>
  .search {
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
    margin-bottom: var(--space-12);
  }

  .scope {
    margin: 0;
    padding: 0 var(--space-2);
    font-size: var(--text-caption);
    color: var(--color-text-muted);
  }

  .conversations {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    /* Room for the focus ring of the entries. */
    padding: var(--space-2);
    margin: 0 calc(-1 * var(--space-2));
  }

  h2 {
    margin: var(--space-14) var(--space-14) var(--space-4);
    font-size: var(--text-small);
    font-weight: var(--weight-medium);
    color: var(--color-text-muted);
  }

  h2:first-child {
    margin-top: var(--space-6);
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  /* The frame styles the side's buttons (`Frame.svelte`); an entry adds its two lines. */
  .conversations .conversation {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    padding: var(--space-12) var(--space-14);
  }

  .preview {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .conversation[aria-current="true"] {
    background: var(--color-surface-raised);
    font-weight: var(--weight-medium);
  }

  .time {
    font-size: var(--text-small);
    font-weight: var(--weight-regular);
    color: var(--color-text-muted);
  }

  .note {
    margin: var(--space-12) var(--space-14);
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  .note p {
    margin: 0 0 var(--space-8);
  }

  .conversations .retry {
    display: inline-block;
    width: auto;
    min-height: var(--target-compact);
    padding: 0 var(--space-12);
    color: var(--color-accent);
    text-decoration: underline;
  }

  .end {
    height: 1px;
  }
</style>
