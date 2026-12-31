<script lang="ts">
  // One line of a setting or of a list: its title and help on the left, what
  // acts on it on the right, a hairline below. `control` is a field the title
  // labels, so a click on the title reaches it and a screen reader reads the
  // title then the help. `actions` are buttons or a value: the title labels
  // nothing, and its `id` is there to describe them. `onchoose` makes the
  // title and its help a button that opens what the line names. Stacked, the
  // title sits above its control, which takes the row's width, with no line:
  // a form's field, as the journey's steps draw them.
  import type { Snippet } from "svelte";
  import type { HTMLAttributes } from "svelte/elements";
  import ListItem from "./ListItem.svelte";

  type Ids = [id: string, helpId: string | undefined];

  interface Props extends Omit<HTMLAttributes<HTMLElement>, "title" | "children"> {
    as?: "div" | "li";
    title?: string;
    /** Above the title. */
    eyebrow?: string | null;
    help?: string | null;
    /** The colour of the help, when it warns or says what failed. */
    tone?: "warning" | "problem" | null;
    /** A state or a refusal, read out when it changes; the empty line stays for it. */
    status?: string | null;
    /** The status is a problem. */
    problem?: boolean;
    /** Receives the id the field must carry, and the help's id. */
    control?: Snippet<Ids>;
    /** Receives the title's id, and the help's id. */
    actions?: Snippet<Ids>;
    /** More lines under the help. */
    children?: Snippet;
    onchoose?: () => void;
    /** What `onchoose` opens is the one shown. */
    current?: boolean;
    stacked?: boolean;
  }

  let {
    as = "div",
    title,
    eyebrow = null,
    help = null,
    tone = null,
    status,
    problem = false,
    control,
    actions,
    children,
    onchoose,
    current = false,
    stacked = false,
    class: extra,
    ...rest
  }: Props = $props();
  const id = $props.id();
  const titleId = `${id}-title`;
  const helpId = $derived(help ? `${id}-help` : undefined);
</script>

{#snippet heading()}
  {#if eyebrow}<span class="eyebrow text-small">{eyebrow}</span>{/if}
  {#if control && !onchoose}
    <label class="title" for={id}>{title}</label>
  {:else if title !== undefined}
    <span class="title" id={titleId}>{title}</span>
  {/if}
  {#if help}<span class="help text-caption" class:warning={tone === "warning"} class:problem={tone === "problem"} id={helpId}>{help}</span>{/if}
{/snippet}

{#if stacked}
  <div class={["field", extra]} {...rest}>
    <label for={id}>{title}</label>
    <div class="control">{@render control?.(id, helpId)}</div>
    {#if help}<p id={helpId} class="help text-caption">{help}</p>{/if}
  </div>
{:else}
  <svelte:element this={as} class={["row", extra]} {...rest}>
    <div class="text">
      {#if onchoose}
        <ListItem stack bare class="choose" aria-current={current ? "true" : undefined} onclick={onchoose}>
          {@render heading()}
        </ListItem>
      {:else}
        {@render heading()}
      {/if}
      {@render children?.()}
      {#if status !== undefined}
        <p class="status text-caption" class:problem role="status">{status ?? ""}</p>
      {/if}
    </div>
    {#if control || actions}
      <div class="end">
        {@render control?.(id, helpId)}
        {@render actions?.(titleId, helpId)}
      </div>
    {/if}
  </svelte:element>
{/if}

<style>
  .row {
    display: flex;
    align-items: center;
    gap: var(--space-16);
    padding: var(--space-12) 0;
    border-bottom: var(--stroke-hairline) solid var(--color-line-faint);
    font-size: var(--text-body);
  }

  .text {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .end {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    align-items: center;
    gap: var(--space-8);
    /* A control that cannot shrink narrows the title, never covers it. */
    min-width: min-content;
    max-width: 60%;
  }

  .end > :global(select) {
    max-width: 100%;
  }

  .eyebrow,
  .title,
  .help {
    display: block;
  }

  .help {
    font-weight: var(--weight-regular);
  }

  .eyebrow {
    color: var(--color-accent);
    font-weight: var(--weight-medium);
  }

  label {
    cursor: pointer;
  }

  .help.warning {
    color: var(--color-warning);
  }

  .help.problem,
  .status.problem {
    color: var(--color-danger);
  }

  .status {
    margin: 0;
  }

  .text :global(.choose) {
    gap: 0;
    min-height: 0;
    padding: 0;
  }

  .text :global(.choose .title) {
    font-weight: var(--weight-medium);
  }

  .field {
    display: flex;
    flex-direction: column;
    width: 100%;
    font-size: var(--text-body);
    line-height: var(--leading-body);
    color: var(--color-text);
  }

  .control {
    display: flex;
    flex-direction: column;
    margin-top: var(--space-8);
  }

  .field .help {
    margin: var(--space-4) 0 0;
  }
</style>
