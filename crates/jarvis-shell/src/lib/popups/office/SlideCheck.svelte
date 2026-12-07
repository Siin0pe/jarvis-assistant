<script lang="ts">
  // « Vérifié par rendu » (JAR-163, mockup `PopupOffice.dc.html`): the
  // content of a second side card, the render of the slide Jarvis added and
  // what its check found. The render is the plugin's image (JAR-27), shown
  // as an image, never as markup.
  import type { SlideRendered } from "./changes";

  let { slide }: { slide: SlideRendered } = $props();
</script>

<img src={slide.image} alt={slide.alt} />
<p>{slide.verdict}</p>

<style>
  /*
   * On a short screen the render shrinks, so the verdict stays in view: the
   * card's `--popup-top` (the frame's, inherited) plus about 260 px of
   * heading, verdict and margins is what the render cannot take.
   */
  img {
    display: block;
    width: 100%;
    max-height: max(120px, calc(100vh - var(--popup-top, 48px) - 260px));
    object-fit: contain;
    border-radius: var(--radius);
    background: #ffffff;
  }

  p {
    margin: var(--space-12) 0 0;
    font-size: var(--text-caption);
    line-height: var(--leading-body);
    color: var(--color-text-muted);
  }
</style>
