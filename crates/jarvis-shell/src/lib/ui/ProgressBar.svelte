<script lang="ts">
  // A progress bar (the first launch's download): a 6 px track and its fill,
  // with the mockups' light sweep while it runs. `value` is a share from 0 to
  // 1; without one, the bar says the end is unknown. `valueText` says the
  // progress in words (« 8,1 Go sur 13,4 Go »). With `meter`, the bar shows a
  // level that goes up and down (the microphone's): no sweep.
  import { texts } from "../texts";

  interface Props {
    value?: number;
    label: string;
    valueText?: string;
    /** The core or the system asked for less motion: no sweep, no fill transition. */
    still?: boolean;
    meter?: boolean;
  }

  let { value, label, valueText, still = false, meter = false }: Props = $props();

  // A share outside 0..1 (a size that grew) is shown at the nearest end; one
  // that is not a number (0 of an unknown 0) is an unknown end.
  const share = $derived(value === undefined || !Number.isFinite(value) ? undefined : Math.min(1, Math.max(0, value)));
  const percent = $derived(share === undefined ? undefined : Math.round(share * 100));
</script>

<div
  class="track"
  class:still
  role={meter ? "meter" : "progressbar"}
  aria-label={label}
  aria-valuemin={0}
  aria-valuemax={100}
  aria-valuenow={percent}
  aria-valuetext={valueText ?? (percent === undefined ? texts.progress.indeterminate : undefined)}
>
  <div class="fill" class:indeterminate={share === undefined} style:width={share === undefined ? undefined : `${share * 100}%`}>
    {#if share !== undefined && share < 1 && !still && !meter}<span class="shine"></span>{/if}
  </div>
</div>

<style>
  .track {
    height: var(--size-track);
    border-radius: var(--radius);
    background: var(--color-line-faint);
    overflow: hidden;
  }

  .fill {
    position: relative;
    height: 100%;
    border-radius: var(--radius);
    background: var(--color-accent);
    overflow: hidden;
    transition: width var(--duration-fade) var(--ease-out);
  }

  .indeterminate {
    width: var(--size-sweep);
    animation: slide var(--duration-shine) var(--ease-pulse) infinite;
  }

  .shine {
    position: absolute;
    inset: 0 auto 0 0;
    width: var(--size-sweep);
    background: linear-gradient(90deg, transparent, var(--color-shine), transparent);
    animation: shine var(--duration-shine) var(--ease-pulse) infinite;
  }

  /* The core's `reducedMotion` setting: the bar steps to its value,
     and an unknown end stops sweeping. */
  .still .fill,
  .still .shine {
    animation: none;
  }

  .still .fill {
    transition: none;
  }

  @keyframes shine {
    from {
      transform: translateX(-100%);
    }
    to {
      transform: translateX(var(--size-sweep-end));
    }
  }

  @keyframes slide {
    from {
      transform: translateX(-100%);
    }
    to {
      transform: translateX(var(--size-shine-end));
    }
  }
</style>
