<script lang="ts">
  // A settings section whose core does not exist yet (JAR-150): it stays in
  // the menu and says what is missing and which ticket brings it, rather
  // than showing controls that would pretend to work (HUD rules, § 5).
  import { texts } from "../texts";

  let { text }: { text: string } = $props();
</script>

<div class="missing">
  <p class="title">{texts.missingTitle}</p>
  <p class="text">{text}</p>
</div>

<style>
  .missing {
    max-width: 560px;
    margin-top: var(--space-24);
    padding: var(--space-16) var(--space-18);
    border: var(--stroke-hairline) dashed var(--color-line-faint);
    border-radius: var(--radius);
  }

  p {
    margin: 0;
  }

  .title {
    font-size: var(--text-body);
    font-weight: var(--weight-semibold);
  }

  .text {
    margin-top: var(--space-4);
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }
</style>
