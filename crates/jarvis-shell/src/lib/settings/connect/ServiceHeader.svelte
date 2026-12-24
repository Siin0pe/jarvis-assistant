<script lang="ts">
  // A service's icon and name, and how far to trust its server.
  import type { CatalogueId } from "../../protocol/CatalogueId";
  import ServiceIcon from "./ServiceIcon.svelte";

  let {
    service,
    name,
    tag = null,
    trusted = false,
  }: {
    service: CatalogueId | null;
    name: string;
    tag?: string | null;
    trusted?: boolean;
  } = $props();
</script>

<div class="who">
  <ServiceIcon {service} />
  <div class="about">
    <p class="name">{name}</p>
    {#if tag !== null}
      <p class="tag" class:trusted>{tag}</p>
    {/if}
  </div>
</div>

<style>
  .who {
    display: flex;
    align-items: center;
    gap: var(--space-12);
  }

  .about {
    min-width: 0;
  }

  p {
    margin: 0;
    overflow-wrap: anywhere;
  }

  .name {
    font-size: var(--text-section);
    font-weight: var(--weight-semibold);
    line-height: var(--leading-title);
  }

  .tag {
    font-size: var(--text-small);
    color: var(--color-text-soft);
  }

  .trusted {
    color: var(--color-success);
  }
</style>
