<script lang="ts">
  // Spacing, shapes, shadows and motion tokens, each shown in use.
  const spaces = [2, 4, 6, 8, 10, 12, 14, 16, 18, 20, 24, 28, 32, 36, 40, 44, 56, 64, 72];
  const shadows = ["popup", "card", "window", "glow"];
  const motions = [
    "--duration-switch",
    "--duration-word",
    "--duration-fade",
    "--duration-enter",
    "--duration-draw",
    "--duration-caret",
    "--duration-boot",
    "--duration-beat",
    "--ease-out",
    "--ease-fade",
    "--ease-pulse",
  ];

  // The values the page computes, so the table never goes stale.
  let section: HTMLElement | undefined = $state();
  let values: Record<string, string> = $state({});
  $effect(() => {
    if (!section) return;
    const style = getComputedStyle(section);
    values = Object.fromEntries(motions.map((name) => [name, style.getPropertyValue(name).trim()]));
  });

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
    <div class="panel">
      <span class="corner tl"></span><span class="corner tr"></span>
      <span class="corner bl"></span><span class="corner br"></span>
      <p class="text-section">Panneau</p>
      <p class="text-caption">Coins en équerre de 10 px, fond translucide</p>
    </div>
    <button type="button" class="primary text-label">Web</button>
    <button type="button" class="ghost text-label">Réduire</button>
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
      <dd class="text-small num">{values[name] ?? ""}</dd>
    {/each}
  </dl>
  <div class="replay">
    <button type="button" class="ghost text-label" onclick={() => (replay += 1)}>Rejouer l'entrée</button>
    {#key replay}
      <p class="enter text-answer">Entrée : --duration-enter, --ease-out</p>
    {/key}
  </div>
</section>

<style>
  h2 {
    margin: var(--space-40) 0 var(--space-16);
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
    padding: var(--space-18) var(--space-20);
    background: var(--color-panel-glass);
  }

  .panel p {
    margin: 0;
  }

  .corner {
    position: absolute;
    width: var(--bracket-size);
    height: var(--bracket-size);
    border: 0 solid var(--color-accent);
  }

  .tl {
    left: 0;
    top: 0;
    border-left-width: var(--stroke-hairline);
    border-top-width: var(--stroke-hairline);
  }

  .tr {
    right: 0;
    top: 0;
    border-right-width: var(--stroke-hairline);
    border-top-width: var(--stroke-hairline);
  }

  .bl {
    left: 0;
    bottom: 0;
    border-left-width: var(--stroke-hairline);
    border-bottom-width: var(--stroke-hairline);
  }

  .br {
    right: 0;
    bottom: 0;
    border-right-width: var(--stroke-hairline);
    border-bottom-width: var(--stroke-hairline);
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
    gap: var(--space-6) var(--space-24);
    margin: 0;
  }

  .motions dd {
    margin: 0;
  }

  .replay {
    display: flex;
    align-items: center;
    gap: var(--space-24);
    margin-top: var(--space-20);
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
