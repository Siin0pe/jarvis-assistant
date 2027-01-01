<script lang="ts">
  // One line of « Fonctions »: the name, opening under the line what it names,
  // and what it says of itself; on the right its switch, or a connection's
  // state. A line a link names is scrolled to.
  import { tick, type Snippet } from "svelte";
  import CoreSwitch from "../ui/CoreSwitch.svelte";
  import Message from "../ui/Message.svelte";
  import Row from "../ui/Row.svelte";
  import { texts } from "../texts";

  let {
    name,
    line,
    problem = false,
    on = null,
    status = null,
    refusal,
    open,
    reveal = false,
    switching = false,
    onchoose,
    onswitch,
    children,
  }: {
    name: string;
    /** Under the name. */
    line: string;
    /** The line says a problem. */
    problem?: boolean;
    /** The switch's position, as the core says it; `null` draws no switch. */
    on?: boolean | null;
    /** In the switch's place: a connection's state. */
    status?: { text: string; ok: boolean } | null;
    /** Why the last move of the switch was refused. */
    refusal?: string | null;
    /** What it names shows under it. */
    open: boolean;
    /** A link names this line: it is scrolled to. */
    reveal?: boolean;
    /** A move is on its way to the core. */
    switching?: boolean;
    onchoose: () => void;
    /** The user moved the switch to `on`. */
    onswitch?: (on: boolean) => void;
    children: Snippet;
  } = $props();

  let element: HTMLLIElement | undefined = $state();
  const id = $props.id();

  $effect(() => {
    if (reveal) element?.scrollIntoView({ block: "start" });
  });

  /** The line open above closes and the list moves up: the clicked one stays in view. */
  async function choose(): Promise<void> {
    onchoose();
    await tick();
    element?.firstElementChild?.scrollIntoView({ block: "nearest" });
  }
</script>

{#snippet toggle()}
  <CoreSwitch
    checked={on ?? false}
    label={texts.functions.enable(name)}
    pending={switching}
    onchange={(wanted) => onswitch?.(wanted)}
  />
{/snippet}

{#snippet holds()}
  {#if status !== null}
    <Message as="span" tone={status.ok ? "ok" : "neutral"} id="{id}-state">{status.text}</Message>
  {/if}
{/snippet}

<li class={["item", { off: on === false }]} bind:this={element}>
  <Row
    class="function-row"
    title={name}
    help={line}
    tone={problem ? "problem" : null}
    status={refusal === undefined ? undefined : (refusal ?? "")}
    problem={Boolean(refusal)}
    expanded={open}
    controls="{id}-pane"
    onchoose={() => void choose()}
    describedby={status === null ? undefined : `${id}-state`}
    control={on === null ? undefined : toggle}
    actions={status === null ? undefined : holds}
  />
  {#if open}
    <div class="pane" id="{id}-pane">{@render children()}</div>
  {/if}
</li>

<style>
  .item {
    border-bottom: var(--stroke-hairline) solid var(--color-line-faint);
  }

  /* The line's hairline is the item's, under what it opens. */
  .item > :global(.function-row) {
    border-bottom: 0;
  }

  .pane {
    padding: 0 0 var(--space-12) var(--space-24);
  }
</style>
