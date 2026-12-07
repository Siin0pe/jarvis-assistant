<script lang="ts">
  // The web search popup (JAR-161, `PopupWeb.dc.html`): the answer with its
  // citations at the left, the « Sources » panel at the right, in the popup
  // frame's center placement. A citation and its source put each other
  // forward while the pointer or the focus is on one of them; a citation
  // pressed moves the focus to its source. The data is typed text only
  // (`sources.ts`); nothing here renders HTML.
  import { prefersReducedMotion } from "svelte/motion";
  import { texts } from "../../texts";
  import MiniCore from "../MiniCore.svelte";
  import PopupFrame from "../PopupFrame.svelte";
  import { rowMotion, type FrameMotion } from "../motion";
  import Answer from "./Answer.svelte";
  import SourceList from "./SourceList.svelte";
  import type { WebAnswer } from "./sources";

  interface Props {
    data: WebAnswer;
    /** The frame's entry and leave. */
    motion: FrameMotion;
    /** Time since the popup opened, on the HUD's clock: the sources come in one after another. */
    elapsedMs: number;
    /** A source the owner puts forward whatever the pointer does (the demo's timeline). */
    emphasis?: number | null;
    onclose: () => void;
  }

  let { data, motion, elapsedMs, emphasis = null, onclose }: Props = $props();
  const id = $props.id();

  let pointed: number | null = $state(null);
  const emphasized = $derived(emphasis ?? pointed);

  const idOf = (number: number) => `${id}-source-${number}`;

  function follow(cite: number) {
    pointed = cite;
    document.getElementById(idOf(cite))?.focus();
  }
</script>

{#snippet badge()}
  <MiniCore />
{/snippet}

{#snippet sourceList()}
  <SourceList
    sources={data.sources}
    {idOf}
    {emphasized}
    rowMotion={(index) => rowMotion(index, elapsedMs, prefersReducedMotion.current)}
    onpoint={(number) => (pointed = number)}
  />
{/snippet}

<PopupFrame
  placement="center"
  title={texts.popups.web.found(data.sources.length)}
  privacy={texts.popups.web.privacy}
  {motion}
  {onclose}
  {badge}
  aside={{ title: texts.popups.web.sources, subtitle: texts.popups.web.query(data.query), content: sourceList }}
>
  <Answer
    question={data.question}
    answer={data.answer}
    sources={data.sources}
    {emphasized}
    onpoint={(cite) => (pointed = cite)}
    onfollow={follow}
  />
</PopupFrame>
