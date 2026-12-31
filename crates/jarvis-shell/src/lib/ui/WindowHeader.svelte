<script lang="ts">
  // The heading of the HUD's windows (the validated mockup's `.win > header`):
  // an eyebrow, the title that names the window, a line under it and the close
  // cross, with the window's own controls beside the cross. Other attributes
  // go to the `header`, which a window may be dragged by.
  import type { Snippet } from "svelte";
  import type { HTMLAttributes } from "svelte/elements";
  import IconButton from "./IconButton.svelte";

  let {
    title,
    titleId,
    titleLang,
    level = 2,
    tone = "section",
    eyebrow,
    subtitle,
    subtitleLang,
    close,
    badge,
    actions,
    ...rest
  }: Omit<HTMLAttributes<HTMLElement>, "title" | "children"> & {
    title: string;
    /** For the window's `aria-labelledby`. */
    titleId: string;
    /** The title's language, when it is not the HUD's (WCAG 3.1.2). */
    titleLang?: string;
    level?: 2 | 3;
    /**
     * How the title reads: a window's name, the user's `request` a centred
     * window answers, or a `part` of a window beside its content.
     */
    tone?: "section" | "request" | "part";
    /** A short accent line above the title, naming what the window is. */
    eyebrow?: string;
    subtitle?: string;
    /** The subtitle's language, when it is not the HUD's (WCAG 3.1.2). */
    subtitleLang?: string;
    /** The cross, none when another part of the window holds it. */
    close?: { label: string; onclick: () => void; disabled?: boolean };
    /** Drawn before the title. */
    badge?: Snippet;
    /** Drawn before the cross. */
    actions?: Snippet;
  } = $props();

  const TITLE = {
    section: "text-section",
    request: "text-subtitle weight-medium leading-title",
    part: "text-body weight-medium",
  };
</script>

<header {...rest}>
  <div class="heading">
    {#if eyebrow}
      <p class="eyebrow text-eyebrow">{eyebrow}</p>
    {/if}
    <div class="name">
      {@render badge?.()}
      <svelte:element this={`h${level}`} id={titleId} class={["title", tone, TITLE[tone]]} lang={titleLang} tabindex="-1">{title}</svelte:element>
    </div>
    {#if subtitle}
      <p class="subtitle text-caption" lang={subtitleLang}>{subtitle}</p>
    {/if}
  </div>
  {#if actions || close}
    <div class="actions">
      {@render actions?.()}
      {#if close}
        <IconButton
          class="close"
          size="small"
          label={close.label}
          icon="close"
          aria-disabled={close.disabled}
          onclick={close.onclick}
        />
      {/if}
    </div>
  {/if}
</header>

<style>
  header {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--space-16);
  }

  .heading {
    flex: 1;
    min-width: 0;
  }

  .eyebrow {
    margin: 0 0 var(--space-8);
  }

  .name {
    display: flex;
    align-items: center;
    gap: var(--space-16);
  }

  .title {
    min-width: 0;
    margin: 0;
    overflow-wrap: anywhere;
  }

  /* A long or pasted request leaves the window to the answer under it. */
  .title.request {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    overflow: hidden;
    max-width: var(--width-prose);
    letter-spacing: var(--tracking-title);
    color: var(--color-text-muted);
  }

  .title.part {
    letter-spacing: normal;
    color: var(--color-text-muted);
  }

  /* Focused to announce the window, not to be acted on: no ring. */
  .title:focus {
    outline: none;
  }

  .subtitle {
    margin: var(--space-4) 0 0;
    color: var(--color-text-muted);
  }

  /* The controls sit into the window's padding, as the mockup's cross. */
  .actions {
    display: flex;
    gap: var(--space-4);
    margin: calc(-1 * var(--space-8)) calc(-1 * var(--space-8)) 0 0;
  }
</style>
