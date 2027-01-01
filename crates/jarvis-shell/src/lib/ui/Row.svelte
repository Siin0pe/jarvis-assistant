<script lang="ts">
  // One line of a setting or of a list: its title and help on the left, what
  // acts on it on the right, a hairline below. `control` is a field the title
  // labels, so a click on the title reaches it and a screen reader reads the
  // title then the help. `actions` are buttons or a value: the title labels
  // nothing, and its `id` is there to describe them. `onchoose` makes the
  // title and its help a button that opens what the line names; with
  // `expanded`, it opens it under the line, a chevron saying so. Stacked, the
  // title sits above its control, which takes the row's width, with no line:
  // a form's field, as the journey's steps draw them.
  import type { Snippet } from "svelte";
  import type { HTMLAttributes } from "svelte/elements";
  import Icon from "./Icon.svelte";
  import ListItem from "./ListItem.svelte";
  import Message from "./Message.svelte";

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
    /** Drawn before the text: an icon. */
    lead?: Snippet;
    /** More lines under the help; receives the title's id. */
    children?: Snippet<[titleId: string]>;
    onchoose?: () => void;
    /** What `onchoose` opens is the one shown. */
    current?: boolean;
    /** What `onchoose` opens shows under the line, or not. */
    expanded?: boolean;
    /** The id of what shows under the line. */
    controls?: string;
    /** The id of what else describes the button that opens the line. */
    describedby?: string;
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
    lead,
    children,
    onchoose,
    current = false,
    expanded,
    controls,
    describedby,
    stacked = false,
    class: extra,
    ...rest
  }: Props = $props();
  const id = $props.id();
  const titleId = `${id}-title`;
  const helpId = $derived(help ? `${id}-help` : undefined);
</script>

{#snippet heading()}
  {#if eyebrow}<span class="eyebrow text-eyebrow">{eyebrow}</span>{/if}
  {#if control && !onchoose}
    <label class={["title", { "weight-medium": onchoose }]} for={id}>{title}</label>
  {:else if title !== undefined}
    <span class={["title", { "weight-medium": onchoose }]} id={titleId}>{title}</span>
  {/if}
  {#if help}<Message as="span" tone={tone === "problem" ? "error" : tone === "warning" ? "wait" : "neutral"} class="help" id={helpId}>{help}</Message>{/if}
{/snippet}

{#if stacked}
  <div class={["field text-body", extra]} {...rest}>
    <label for={id}>{title}</label>
    <div class="control">{@render control?.(id, helpId)}</div>
    {#if help}<p id={helpId} class="help text-caption">{help}</p>{/if}
  </div>
{:else}
  <svelte:element this={as} class={["row text-body", extra]} {...rest}>
    {@render lead?.()}
    <div class="text">
      {#if onchoose && expanded !== undefined}
        <ListItem bare class="choose disclosure" aria-expanded={expanded} aria-controls={expanded ? controls : undefined} aria-describedby={describedby} onclick={onchoose}>
          <span class="chevron"><Icon name="next" /></span>
          <span>{@render heading()}</span>
        </ListItem>
      {:else if onchoose}
        <ListItem stack bare class="choose" aria-current={current ? "true" : undefined} onclick={onchoose}>
          {@render heading()}
        </ListItem>
      {:else}
        {@render heading()}
      {/if}
      {@render children?.(titleId)}
      {#if status !== undefined}
        <Message tone={problem ? "error" : "neutral"} class="status" role="status">{status ?? ""}</Message>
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
    max-width: var(--size-row-control);
  }

  .end > :global(select) {
    max-width: 100%;
  }

  .eyebrow,
  .title {
    display: block;
  }

  .text :global(.help) {
    display: block;
  }

  label {
    cursor: pointer;
  }

  .text :global(.status) {
    margin: 0;
  }

  .text :global(.choose) {
    gap: 0;
    min-height: 0;
    padding: 0;
  }

  .text :global(.disclosure) {
    gap: var(--space-8);
  }

  .chevron {
    flex: none;
    width: var(--icon-small);
    height: var(--icon-small);
    transition: transform var(--duration-switch) var(--ease-out);
  }

  .text :global(.disclosure[aria-expanded="true"] .chevron) {
    transform: rotate(90deg);
  }

  .field {
    display: flex;
    flex-direction: column;
    width: 100%;
    color: var(--color-text);
  }

  .control {
    display: flex;
    flex-direction: column;
    margin-top: var(--space-8);
  }

  .field .help {
    margin: var(--space-4) 0 0;
    color: var(--color-text-muted);
  }
</style>
