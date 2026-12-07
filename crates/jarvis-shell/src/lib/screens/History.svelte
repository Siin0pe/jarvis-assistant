<script lang="ts">
  // The history (JAR-156, EF-15): the conversations listed and searched on
  // the left, the one open on the right. Everything comes from the core's
  // `history.list`, `history.get` and `profile.list`.
  import { untrack } from "svelte";
  import type { Send } from "../bridge/send";
  import type { Clock } from "../clock";
  import { HistoryList } from "../history/list.svelte";
  import { SessionReader } from "../history/session.svelte";
  import SessionDetail from "../history/SessionDetail.svelte";
  import SessionList from "../history/SessionList.svelte";
  import type { Navigator } from "../nav/navigator.svelte";
  import { texts } from "../texts";
  import Frame from "./Frame.svelte";

  let { nav, send, clock }: { nav: Navigator; send: Send; clock: Clock } = $props();

  const list = untrack(() => new HistoryList(send, clock));
  const reader = untrack(() => new SessionReader(send));
  // The newest conversation opens with the screen, as the mockup shows it.
  void list.search("").then(() => {
    const first = list.sessions[0];
    if (first !== undefined && reader.selected === null) void reader.open(first.id);
  });
  void reader.loadProfiles();
</script>

<Frame {nav} label={texts.nav.history} showLabel={false} sideWidth="340px">
  {#snippet side()}
    <SessionList {list} selected={reader.selected} onselect={(id) => void reader.open(id)} />
  {/snippet}
  <SessionDetail {reader} nowMs={list.nowMs} listed={list.sessions.length > 0} />
</Frame>
