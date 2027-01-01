<script lang="ts">
  // The full screen's discreet actions, in the top left corner: the settings,
  // the history and the help. Escape and Ctrl+E have no icon of their own: the
  // help names them, and its line does what the key does. In the minimal view
  // only « Tout afficher » stays. The help lists the keys that work: shown on a
  // click, closed by a second click, Escape, a press outside or the focus
  // leaving the corner. Each action is an `IconButton`, named for a screen
  // reader and in its tooltip. The help is a panel titled « Raccourcis »: each
  // line draws its keys as keys and names the action beside them, in a cut
  // frame, as the approval card. It fades in and out, still under
  // `prefers-reduced-motion`.
  // While a downloaded update waits, the gear carries a small square in the
  // accent, the still mark of `StatusBadge`, and its name says so; the page
  // decides where the gear leads.
  import { tick } from "svelte";
  import type { Attachment } from "svelte/attachments";
  import { texts } from "../../texts";
  import Button from "../../ui/Button.svelte";
  import IconButton from "../../ui/IconButton.svelte";
  import Kbd from "../../ui/Kbd.svelte";
  import type { KeyHint } from "../keys";

  let {
    onsettings,
    onhistory,
    onreduce,
    onminimal,
    minimal = false,
    hints = [],
    updateReady = false,
  }: {
    onsettings: () => void;
    onhistory: () => void;
    /** Reduces Jarvis to the orb, from the help's line. */
    onreduce: () => void;
    /** Switches the minimal view; no way to it without it. */
    onminimal?: () => void;
    /** Whether the minimal view is on. */
    minimal?: boolean;
    /** The keys that work, as the help lists them; no help without one. */
    hints?: readonly KeyHint[];
    /** Whether a downloaded update waits for a restart. */
    updateReady?: boolean;
  } = $props();

  const settingsLabel = $derived(updateReady ? texts.nav.settingsUpdate : texts.nav.settings);

  let helpOpen = $state(false);
  let corner = $state<HTMLElement>();
  const helpId = $props.id();

  // Ctrl+E leaves the focus on the help's button, which goes with no focusout.
  $effect.pre(() => {
    if (minimal) helpOpen = false;
  });

  // « Tout afficher » leaves with the view it ends: its focus goes to the
  // first action rather than to the page.
  $effect.pre(() => {
    if (!minimal && corner?.contains(document.activeElement) && document.activeElement?.hasAttribute("aria-pressed")) {
      void tick().then(() => corner?.querySelector("button")?.focus());
    }
  });

  // Escape closes the help first, wherever the focus is; the window's Escape
  // (reduce) waits.
  function onkeydown(event: KeyboardEvent): void {
    if (event.key !== "Escape" || !helpOpen) return;
    event.preventDefault();
    event.stopPropagation();
    closeHelp();
  }

  // A focus inside the corner goes back to the help's button, not to the page
  // with the panel that hides.
  function closeHelp(): void {
    if (corner?.contains(document.activeElement)) corner.querySelector<HTMLElement>("button[aria-expanded]")?.focus();
    helpOpen = false;
  }

  function onpointerdown(event: PointerEvent): void {
    if (helpOpen && event.target instanceof Node && !corner?.contains(event.target)) helpOpen = false;
  }

  function onfocusout(event: FocusEvent): void {
    const to = event.relatedTarget;
    if (!(to instanceof Node && (event.currentTarget as Node).contains(to))) helpOpen = false;
  }

  // A press inside keeps the focus where it is, or WebKit closes the help
  // before the click.
  const keepsFocus: Attachment<HTMLElement> = (node) => {
    const keep = (event: MouseEvent) => event.preventDefault();
    node.addEventListener("mousedown", keep);
    return () => node.removeEventListener("mousedown", keep);
  };

  function moveOf(move: KeyHint["move"]): (() => void) | undefined {
    if (move === "reduce") return onreduce;
    return move === "minimal" ? onminimal : undefined;
  }
</script>

<svelte:window onkeydowncapture={onkeydown} onpointerdowncapture={onpointerdown} />

<div class="corner" bind:this={corner} {onfocusout}>
  {#if minimal && onminimal !== undefined}
    <!-- A pointer leaves the focus where it was, or Space would press this
         button instead of talking. -->
    <IconButton
      label={texts.nav.minimalView}
      tipText={texts.nav.showAll}
      icon="restore"
      tip="below-start"
      pressed={true}
      onmousedown={(event) => event.preventDefault()}
      onclick={onminimal}
    />
  {:else if !minimal}
    <IconButton label={settingsLabel} icon="settings" tip="below-start" mark={updateReady} onclick={onsettings} />
    <IconButton label={texts.nav.history} icon="history" tip="below-start" onclick={onhistory} />
    {#if hints.length > 0}
      <IconButton
        label={texts.nav.help}
        icon="help"
        tip={helpOpen ? undefined : "below-start"}
        aria-expanded={helpOpen}
        aria-controls={helpId}
        onclick={() => (helpOpen = !helpOpen)}
      />
      <div
        class="help frame-cut"
        id={helpId}
        role="group"
        aria-labelledby="{helpId}-title"
        hidden={!helpOpen}
        {@attach keepsFocus}
      >
        <p class="title text-body weight-regular leading-title" id="{helpId}-title">{texts.keys.title}</p>
        <dl class="text-caption">
          {#each hints as hint (hint.action)}
            {@const move = moveOf(hint.move)}
            <dt>
              <span class="visually-hidden">{hint.keys.join(" + ")}</span>
              <span class="keys" aria-hidden="true">
                {#each hint.keys as key, i (i)}{#if i > 0}<span class="plus">+</span>{/if}<Kbd>{key}</Kbd>{/each}
              </span>
            </dt>
            <dd>
              {#if move !== undefined}
                <Button
                  variant="link"
                  onclick={() => {
                    closeHelp();
                    move();
                  }}>{hint.action}</Button
                >
              {:else}
                {hint.action}
              {/if}
            </dd>
          {/each}
        </dl>
      </div>
    {/if}
  {/if}
</div>

<style>
  .corner {
    position: relative;
    display: flex;
    align-items: center;
  }

  /* Past the bar of functions, which starts under the icons. */
  .help {
    position: absolute;
    top: 100%;
    left: calc(var(--target-min) + var(--space-16));
    z-index: var(--layer-popover);
    display: block;
    margin-top: var(--space-4);
    padding: var(--space-16);
    color: var(--color-text);
    font-family: var(--font-sans);
    white-space: nowrap;
    opacity: 1;
    transform: none;
    /* A short fade and slide from the button; `display` follows, so the
       panel also fades out before it leaves the layout. */
    transition:
      opacity var(--duration-word) var(--ease-out),
      transform var(--duration-word) var(--ease-out),
      display var(--duration-word) allow-discrete;
  }

  .help[hidden] {
    display: none;
    opacity: 0;
    transform: translateY(calc(-1 * var(--space-4)));
  }

  @starting-style {
    .help {
      opacity: 0;
      transform: translateY(calc(-1 * var(--space-4)));
    }
  }

  .title {
    margin: 0 0 var(--space-12);
    padding-bottom: var(--space-8);
    border-bottom: var(--stroke-hairline) solid var(--color-line-faint);
    color: var(--color-accent);
    font-family: var(--font-condensed);
    letter-spacing: var(--tracking-condensed);
  }

  dl {
    display: grid;
    grid-template-columns: auto auto;
    align-items: center;
    gap: var(--space-8) var(--space-16);
    margin: 0;
    color: var(--color-text-soft);
  }

  dt {
    display: flex;
    color: var(--color-text-muted);
  }

  .keys {
    display: inline-flex;
    align-items: center;
    gap: var(--space-4);
  }

  dd {
    margin: 0;
  }
</style>
