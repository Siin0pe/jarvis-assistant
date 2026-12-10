<script lang="ts">
  // The e-mail template surface (JAR-163, mockup `PopupEmail.dc.html`), the
  // content of a center `PopupFrame`: the templates on the left, the message
  // in the middle with its fields to complete highlighted, and on the right
  // one input per field, then « Ouvrir dans la messagerie » and « Copier le
  // texte ». What is typed on the right shows at once in the text.
  //
  // It holds no state but the copy's outcome: the owner keeps the template
  // shown and the values, so the demo can type them on its clock. Jarvis
  // sends nothing: opening the message is the plugin's (`onopen`, JAR-30),
  // and without it the button is off and says so. A popup shown by a plugin
  // gives its own `actions` snippet instead (`tool.run`, JAR-22), and hides
  // the list of templates: it shows the one the plugin sent.
  import type { Snippet } from "svelte";
  import Button from "../../ui/Button.svelte";
  import TextField from "../../ui/TextField.svelte";
  import { texts } from "../../texts";
  import type { MailTemplatePart } from "../../protocol/MailTemplatePart";
  import { filled, missingFields, plainText, type FieldValues, type MailTemplate } from "./template";

  interface Props {
    templates: MailTemplate[];
    /** The template shown; the first one when it names none of them. */
    selectedId: string;
    values: FieldValues;
    onselect: (templateId: string) => void;
    onfill: (fieldId: string, value: string) => void;
    /** « Nouveau modèle »; absent, the entry is off. */
    oncreate?: () => void;
    /** « Ouvrir dans la messagerie »; absent, the button is off and says why. */
    onopen?: (text: string) => void;
    /** The buttons a plugin's popup offers, instead of `onopen`. */
    actions?: Snippet;
    /** Whether the list of templates is shown; a plugin's popup has one template. */
    list?: boolean;
    /** Puts the text on the clipboard (the system's by default). */
    copy?: (text: string) => Promise<void>;
  }

  let {
    templates,
    selectedId,
    values,
    onselect,
    onfill,
    oncreate,
    onopen,
    actions,
    list = true,
    copy = (text) => navigator.clipboard.writeText(text),
  }: Props = $props();
  const id = $props.id();
  const t = texts.popups.mail;

  const template = $derived(templates.find((each) => each.id === selectedId) ?? templates[0]);
  const missing = $derived(template ? missingFields(template, values).length : 0);
  const text = $derived(template ? plainText(template, values, { to: t.to, subject: t.subject }) : "");

  let copied: "done" | "failed" | null = $state(null);

  async function copyText() {
    const asked = text;
    try {
      await copy(asked);
      // Done for the text on screen only: an edit during the copy says nothing.
      if (asked === text) copied = "done";
    } catch {
      if (asked === text) copied = "failed";
    }
  }

  // A copy said done is of the text as it was: an edit since says nothing.
  $effect(() => {
    void text;
    copied = null;
  });
</script>

{#snippet line(parts: MailTemplatePart[])}
  {#each parts as part, index (index)}
    {#if part.kind === "text"}{part.text}{:else}
      {@const field = template?.fields.find((each) => each.id === part.field)}
      {@const value = filled(values, part.field)}
      <span class="hole" class:filled={value !== null}>{value ?? field?.hole ?? part.field}</span>
    {/if}
  {/each}
{/snippet}

<div class="mail" class:no-list={!list}>
  {#if list}
    <nav aria-label={t.list}>
      <ul>
        {#each templates as each (each.id)}
          <li>
            <button
              type="button"
              class="template"
              aria-current={each.id === template?.id ? "true" : undefined}
              onclick={() => onselect(each.id)}>{each.name}</button
            >
          </li>
        {/each}
      </ul>
      <button type="button" class="template create" disabled={oncreate === undefined} onclick={() => oncreate?.()}
        >{t.newTemplate}</button
      >
    </nav>
  {/if}

  {#if template}
    <article aria-label={t.preview}>
      <dl class="head">
        <div><dt>{t.to}</dt><dd>{template.to}</dd></div>
        <div><dt>{t.subject}</dt><dd>{@render line(template.subject)}</dd></div>
      </dl>
      <div class="body">
        {#each template.body as paragraph, index (index)}
          <p>{@render line(paragraph)}</p>
        {/each}
      </div>
    </article>

    <section class="fields" aria-labelledby="{id}-missing">
      <h3 id="{id}-missing" aria-live="polite">{t.missing(missing)}</h3>
      {#each template.fields as field (field.id)}
        <TextField
          label={field.label}
          showLabel
          placeholder={field.example}
          value={values[field.id] ?? ""}
          oninput={(event) => onfill(field.id, event.currentTarget.value)}
        />
      {/each}
      <p class="note">{t.dictate} {t.nothingSent}</p>
      <div class="actions">
        {#if actions !== undefined}
          {@render actions()}
        {:else}
          <Button variant="primary" disabled={onopen === undefined} onclick={() => onopen?.(text)}>{t.open}</Button>
          {#if onopen === undefined}
            <p class="note">{t.openUnavailable}</p>
          {/if}
        {/if}
        <Button onclick={copyText}>{t.copy}</Button>
        <p class="note" role="status">
          {#if copied === "done"}{t.copied}{:else if copied === "failed"}{t.copyFailed}{/if}
        </p>
      </div>
    </section>
  {/if}
</div>

<style>
  /* The mockup's three columns (240 px, the message, 320 px), inside the frame's padding. */
  .mail {
    display: grid;
    grid-template-columns: 244px minmax(0, 1fr) 300px;
    height: 100%;
    min-height: 0;
  }

  /* A plugin's popup has no template list: the message and its fields. */
  .mail.no-list {
    grid-template-columns: minmax(0, 1fr) 300px;
  }

  nav {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    padding-right: var(--space-8);
    border-right: var(--stroke-hairline) solid var(--color-line-faint);
    overflow: auto;
  }

  ul {
    display: flex;
    flex-direction: column;
    gap: var(--space-2);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .template {
    width: 100%;
    min-height: var(--target-min);
    padding: var(--space-10) var(--space-12);
    border: 0;
    border-radius: var(--radius);
    background: transparent;
    color: var(--color-text);
    font: var(--weight-regular) var(--text-body) var(--font-sans);
    text-align: left;
    cursor: pointer;
  }

  .template:hover,
  .template[aria-current="true"] {
    background: var(--color-surface-raised);
  }

  .template[aria-current="true"] {
    font-weight: var(--weight-medium);
  }

  .create {
    margin-top: var(--space-10);
    color: var(--color-accent);
  }

  .create:disabled {
    color: var(--color-text-muted);
    cursor: not-allowed;
  }

  article {
    display: flex;
    flex-direction: column;
    gap: var(--space-24);
    min-width: 0;
    padding: 0 var(--space-40);
    overflow: auto;
  }

  .head {
    display: flex;
    flex-direction: column;
    gap: var(--space-6);
    margin: 0;
    padding-bottom: var(--space-18);
    border-bottom: var(--stroke-hairline) solid var(--color-line-faint);
    font-size: var(--text-body);
  }

  .head div {
    display: flex;
  }

  dt {
    flex: none;
    width: 60px;
    color: var(--color-text-muted);
  }

  dd {
    margin: 0;
  }

  .body {
    max-width: 560px;
    font-size: var(--text-section);
    line-height: 1.65;
  }

  .body p {
    margin: 0 0 var(--space-14);
    white-space: pre-line;
  }

  /*
   * A field to complete: the mockup's highlight, without its endless pulse,
   * which would keep the HUD drawing at rest (§ 6.5, ENF-02). Once filled,
   * the value reads as text, underlined in the accent.
   */
  .hole {
    padding: 0 var(--space-4);
    border-radius: var(--radius);
    background: rgb(var(--color-accent-rgb) / 0.18);
    color: var(--color-accent);
    transition:
      background-color var(--duration-fade) var(--ease-fade),
      color var(--duration-fade) var(--ease-fade);
  }

  .hole.filled {
    background: transparent;
    color: var(--color-text);
    box-shadow: inset 0 -1px 0 var(--color-accent);
  }

  @media (prefers-reduced-motion: reduce) {
    .hole {
      transition: none;
    }
  }

  .fields {
    display: flex;
    flex-direction: column;
    gap: var(--space-18);
    padding-left: var(--space-28);
    border-left: var(--stroke-hairline) solid var(--color-line-faint);
    overflow: auto;
  }

  h3 {
    margin: 0;
    font-size: var(--text-body);
    font-weight: var(--weight-semibold);
  }

  .note {
    margin: 0;
    font-size: var(--text-small);
    line-height: var(--leading-body);
    color: var(--color-text-muted);
  }

  .actions {
    display: flex;
    flex-direction: column;
    gap: var(--space-8);
    margin-top: auto;
  }
</style>
