<script lang="ts">
  // One theme's colors, each with the value the page actually computes.
  import { readCssVars } from "./cssVars";

  let { theme, title }: { theme: "dark" | "light"; title: string } = $props();

  const groups: { name: string; tokens: string[] }[] = [
    {
      name: "Surfaces",
      tokens: ["bg", "surface", "surface-raised", "bg-glow-center", "bg-glow-mid", "panel-glass", "scrim"],
    },
    { name: "Texte", tokens: ["text", "text-soft", "text-muted"] },
    {
      name: "Accents",
      tokens: ["accent", "on-accent", "warning", "success", "danger"],
    },
    { name: "Traits", tokens: ["line-faint", "line", "line-strong", "danger-line"] },
  ];

  const names = groups.flatMap((group) => group.tokens.map((token) => `--color-${token}`));

  // A text sample in each text color, on the theme's raised surface.
  const samples: [token: string, label: string][] = [
    ["text", "Texte principal"],
    ["text-soft", "secondaire"],
    ["text-muted", "discret"],
    ["warning", "ton accord"],
    ["success", "fait"],
    ["danger", "Supprimer"],
  ];

  let root: HTMLElement | undefined = $state();
  const values = $derived(root ? readCssVars(root, names) : {});
</script>

<section class="palette" data-theme={theme} bind:this={root} aria-label={title}>
  <h3 class="text-section">{title}</h3>
  {#each groups as group (group.name)}
    <h4 class="text-caption">{group.name}</h4>
    <ul>
      {#each group.tokens as token (token)}
        <li>
          <span class="swatch" style:background={`var(--color-${token})`}></span>
          <span class="text-small">--color-{token}</span>
          <span class="text-caption num">{values[`--color-${token}`] ?? ""}</span>
        </li>
      {/each}
    </ul>
  {/each}
  <p class="sample">
    {#each samples as [token, label] (token)}
      <span style:color={`var(--color-${token})`}>{label}</span>
    {/each}
  </p>
</section>

<style>
  .palette {
    padding: var(--space-24);
    background: var(--color-bg);
    color: var(--color-text);
    border: var(--stroke-hairline) solid var(--color-line-faint);
    border-radius: var(--radius);
  }

  h3,
  h4 {
    margin: 0 0 var(--space-8);
  }

  h4 {
    margin-top: var(--space-16);
    font-weight: var(--weight-medium);
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--space-8) var(--space-16);
  }

  li {
    display: grid;
    grid-template-columns: 28px minmax(0, 1fr);
    column-gap: var(--space-10);
    align-items: center;
  }

  li .text-caption {
    grid-column: 2;
  }

  .swatch {
    grid-row: span 2;
    width: 28px;
    height: 28px;
    border-radius: var(--radius);
    border: var(--stroke-hairline) solid var(--color-line);
  }

  .sample {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-14);
    margin: var(--space-20) 0 0;
    padding: var(--space-12) var(--space-14);
    background: var(--color-surface-raised);
  }
</style>
