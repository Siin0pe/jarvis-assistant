<script lang="ts">
  // A service's icon and name, and how far to trust its server.
  import ServiceIcon from "./ServiceIcon.svelte";

  let {
    icon,
    name,
    tag = null,
    trusted = false,
    warned = false,
    letter,
  }: {
    icon: string | null;
    name: string;
    tag?: string | null;
    trusted?: boolean;
    warned?: boolean;
    letter?: string;
  } = $props();
</script>

<div class="who">
  <ServiceIcon {icon} {letter} />
  <div class="about">
    <p class="name">{name}</p>
    {#if tag !== null}
      <p class="tag" class:trusted class:warned>{tag}</p>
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
    font-size: var(--text-body);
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

  .warned {
    color: var(--color-warning);
  }
</style>
