<script lang="ts">
  // The history's left column (mockup `Historique`): the search, then the
  // conversations by day with their time; the next page loads when the end
  // of the list comes into view.
  import { focusOnMount } from "../nav/focus";
  import type { SessionId } from "../protocol/SessionId";
  import { texts } from "../texts";
  import Button from "../ui/Button.svelte";
  import ListItem from "../ui/ListItem.svelte";
  import TextField from "../ui/TextField.svelte";
  import { groupByDay, timeLabel } from "./days";
  import type { HistoryList, ListFailure } from "./list.svelte";
  import Message from "../ui/Message.svelte";

  let {
    list,
    selected,
    onselect,
  }: {
    list: HistoryList;
    /** The conversation open. */
    selected: SessionId | null;
    onselect: (id: SessionId) => void;
  } = $props();

  let text = $state("");
  let scroller: HTMLElement | undefined = $state();
  let end: HTMLElement | undefined = $state();

  const groups = $derived(groupByDay(list.sessions, (s) => s.updatedAtMs, list.nowMs));
  const busy = $derived(list.loading || list.loadingMore);

  // The end of the list in view asks for the next page. Observed again with
  // each page, since `observe` reports the end's visibility at once: a page
  // that leaves the end in view asks for the next one. Never after a failure:
  // only « Réessayer » or a new search asks again, or a refusing core would
  // be asked in a loop. A hidden list has no layout, so its end is never in
  // view. `more` does nothing while a page is on its way.
  $effect(() => {
    // Each page, or a new search, replaces the array (`$state.raw`).
    void list.sessions;
    if (scroller === undefined || end === undefined) return;
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((e) => e.isIntersecting) && list.moreFailure === null) void list.more();
      },
      { root: scroller },
    );
    observer.observe(end);
    return () => observer.disconnect();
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
    autocomplete="off"
    spellcheck="false"
    bind:value={text}
    oninput={() => void list.search(text)}
    {@attach focusOnMount}
  />
</div>

<div class="conversations" bind:this={scroller} aria-busy={busy} data-history-list>
  {#if list.loading}
    <p class="note" role="status">{texts.history.loading}</p>
  {:else if list.failure !== null}
    {#snippet retry()}
      <Button class="retry" onclick={() => void list.search(text)}>{texts.history.retry}</Button>
    {/snippet}
    <Message as="div" class="note history-failure" role="alert" action={retry}>
      <p>{message(list.failure)}</p>
    </Message>
  {:else if list.sessions.length === 0}
    <p class="note" role="status">
      {list.query === null ? texts.history.empty : texts.history.noMatch(list.query)}
    </p>
  {:else}
    {#each groups as group (group.key)}
      <h2>{group.label}</h2>
      <ul>
        {#each group.items as session (session.id)}
          <li data-session-id={session.id}>
            <ListItem
              stack
              class="side-entry conversation"
              aria-current={session.id === selected ? "true" : undefined}
              onclick={() => onselect(session.id)}
            >
              <span class="preview">{session.preview || texts.history.untitled}</span>
              <span class="time">{timeLabel(session.updatedAtMs)}</span>
            </ListItem>
          </li>
        {/each}
      </ul>
    {/each}
    {#if list.loadingMore}
      <p class="note" role="status">{texts.history.loadingMore}</p>
    {:else if list.moreFailure !== null}
      {#snippet retryMore()}
        <Button variant="quiet" class="retry" onclick={() => void list.more()}>{texts.history.retry}</Button>
      {/snippet}
      <Message as="div" class="note history-more-failure" role="alert" action={retryMore}>
        <p>{texts.history.moreFailed}</p>
      </Message>
    {/if}
  {/if}
  <div class="end" bind:this={end}></div>
</div>

<style>
  .search {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    margin-bottom: var(--space-12);
  }

  .conversations {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    /* Room for the focus ring of the entries, and under the last one for the
       fade, so an entry at the list's end is never faded. */
    padding: var(--space-4) var(--space-4) var(--space-32);
    margin: 0 calc(-1 * var(--space-4));
    scroll-padding-bottom: var(--space-32);
    mask-image: linear-gradient(to bottom, var(--color-mask) calc(100% - var(--space-32)), transparent);
  }

  h2 {
    margin: var(--space-12) var(--space-12) var(--space-4);
    font-size: var(--text-small);
    font-weight: var(--weight-medium);
    color: var(--color-text-muted);
  }

  h2:first-child {
    margin-top: var(--space-4);
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .preview {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }

  .time {
    font-size: var(--text-small);
    font-weight: var(--weight-regular);
    color: var(--color-text-muted);
  }

  .note {
    margin: var(--space-12);
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  :global(.history-more-failure) p {
    margin: 0 0 var(--space-8);
  }

  :global(.history-failure),
  :global(.history-more-failure) {
    margin: var(--space-12);
  }

  /* The mockup writes a history it cannot read as body text. */
  :global(.history-failure) {
    font-size: var(--text-body);
    color: var(--color-text);
  }

  :global(.history-failure) p {
    margin: 0 0 var(--space-8);
  }

  .end {
    height: 1px;
  }
</style>
