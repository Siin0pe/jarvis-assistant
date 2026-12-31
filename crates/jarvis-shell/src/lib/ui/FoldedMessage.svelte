<script lang="ts">
  // A message folded to one line: the whole line is the button that unfolds it.
  let { message, hint, onclick }: { message: string; hint: string; onclick: () => void } = $props();
</script>

<button type="button" class="unfold text-body" title={hint} {onclick}>{message}</button>

<style>
  button {
    display: block;
    width: 100%;
    padding: 0;
    border: 0;
    background: none;
    text-align: left;
    color: var(--color-text-soft);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    cursor: pointer;
  }
</style>
