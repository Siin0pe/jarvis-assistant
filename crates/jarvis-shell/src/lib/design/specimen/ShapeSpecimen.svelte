<script lang="ts">
  // Spacing, shapes, shadows and motion tokens, each shown in use.
  import { readCssVars } from "./cssVars";

  const spaces = [4, 8, 12, 16, 24, 32, 48];
  const shadows = ["popup", "card", "glow"];
  const frames = [
    ["frame-glass bracketed", "Verre"],
    ["frame-window", "Fenêtre"],
    ["frame-line", "Filet"],
    ["frame-cut", "Coins coupés"],
  ];
  const motions = [
    "--duration-switch",
    "--duration-word",
    "--duration-fade",
    "--duration-enter",
    "--duration-caret",
    "--duration-turn",
    "--duration-beat",
    "--ease-out",
    "--ease-fade",
    "--ease-pulse",
  ];

  // The values the page computes, so the table never goes stale.
  let section: HTMLElement | undefined = $state();
  const values = $derived(section ? readCssVars(section, motions) : {});

  // Restarts the entry animation: a new key mounts the element again.
  let replay = $state(0);
</script>

<section aria-labelledby="shape-title" bind:this={section}>
  <h2 id="shape-title" class="text-title">Espacements</h2>
  <ul class="spaces">
    {#each spaces as space (space)}
      <li>
        <span class="text-caption num">{space}</span>
        <span class="bar" style:width={`var(--space-${space})`}></span>
      </li>
    {/each}
  </ul>

  <h2 class="text-title">Formes et ombres</h2>
  <div class="shapes">
    {#each frames as [frame, name] (frame)}
      <div class={["panel", frame]}>
        <p class="text-eyebrow">{name}</p>
        <p class="text-caption">{frame}</p>
      </div>
    {/each}
    <button type="button" class="primary text-caption weight-medium">Web</button>
    <button type="button" class="ghost text-caption weight-medium">Réduire</button>
    <button type="button" class="danger">Annuler</button>
    {#each shadows as shadow (shadow)}
      <div class="shadow" style:box-shadow={`var(--shadow-${shadow})`}>
        <span class="text-caption">--shadow-{shadow}</span>
      </div>
    {/each}
  </div>

  <h2 class="text-title">Mouvement</h2>
  <dl class="motions">
    {#each motions as name (name)}
      <dt class="text-caption">{name}</dt>
      <dd class="text-caption num">{values[name] ?? ""}</dd>
    {/each}
  </dl>
  <div class="replay">
    <button type="button" class="ghost text-caption weight-medium" onclick={() => (replay += 1)}>Rejouer l'entrée</button>
    {#key replay}
      <p class="enter text-subtitle">Entrée : --duration-enter, --ease-out</p>
    {/key}
  </div>
</section>

<style>
  h2 {
    margin: var(--space-32) 0 var(--space-16);
  }

  .spaces {
    margin: 0;
    padding: 0;
    list-style: none;
    display: flex;
    align-items: flex-end;
    gap: var(--space-16);
  }

  .spaces li {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--space-4);
  }

  .bar {
    height: var(--space-16);
    background: var(--color-accent);
  }

  .shapes {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-24);
  }

  .panel {
    position: relative;
    width: 280px;
    padding: var(--space-16);
  }

  .panel p {
    margin: 0;
  }

  button {
    min-height: var(--target-min);
    padding: 0 var(--space-16);
    border-radius: var(--radius);
    cursor: pointer;
  }

  .primary {
    border: 0;
    color: var(--color-on-accent);
    background: var(--color-accent);
    clip-path: polygon(
      var(--chamfer-sm) 0,
      100% 0,
      100% calc(100% - var(--chamfer-sm)),
      calc(100% - var(--chamfer-sm)) 100%,
      0 100%,
      0 var(--chamfer-sm)
    );
  }

  .ghost {
    color: var(--color-text);
    background: transparent;
    border: var(--stroke-hairline) solid var(--color-line-strong);
  }

  .danger {
    font-family: var(--font-condensed);
    font-size: var(--text-body);
    letter-spacing: var(--tracking-button);
    color: var(--color-danger);
    background: transparent;
    border: var(--stroke-hairline) solid var(--color-danger-line);
  }

  .shadow {
    width: 160px;
    height: 72px;
    display: grid;
    place-items: center;
    border-radius: var(--radius);
    background: var(--color-surface-raised);
  }

  .motions {
    display: grid;
    grid-template-columns: 200px minmax(0, 1fr);
    gap: var(--space-4) var(--space-24);
    margin: 0;
  }

  .motions dd {
    margin: 0;
  }

  .replay {
    display: flex;
    align-items: center;
    gap: var(--space-24);
    margin-top: var(--space-16);
  }

  .enter {
    margin: 0;
    animation: enter var(--duration-enter) var(--ease-out) both;
  }

  @keyframes enter {
    from {
      opacity: 0;
      transform: translateY(14px);
    }
    to {
      opacity: 1;
      transform: none;
    }
  }
</style>
