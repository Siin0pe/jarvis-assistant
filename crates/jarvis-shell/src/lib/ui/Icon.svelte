<script lang="ts">
  // One icon, in the HUD's stroke, the size of its box: a drawing of the set
  // by its name, or a path the data gives (a service's, `ServiceIcon`).
  // Decorative: what holds it carries the name.
  import { ICONS, type IconName } from "./icons";

  const props: { name: IconName; path?: never } | { path: string; name?: never } = $props();
  const d = $derived(props.path === undefined ? ICONS[props.name] : props.path);
</script>

<svg viewBox="0 0 24 24" aria-hidden="true" focusable="false">
  <path {d}></path>
</svg>

<style>
  svg {
    display: block;
    width: 100%;
    height: 100%;
    fill: none;
    stroke: currentColor;
    stroke-width: var(--stroke-icon);
    stroke-linecap: round;
    stroke-linejoin: round;
  }
</style>
