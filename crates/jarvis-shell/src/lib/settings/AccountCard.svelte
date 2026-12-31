<script lang="ts">
  // One plugin account's page in « Fonctions », under Connexions: its name,
  // the plugin that declares it, the scopes it asks and its state; it is
  // linked or unlinked here, the service's page opening in the browser.
  import type { AccountInfo } from "../protocol/AccountInfo";
  import type { AccountState } from "../protocol/AccountState";
  import type { Lang } from "../protocol/Lang";
  import { localized } from "../localized";
  import { texts } from "../texts";
  import Button from "../ui/Button.svelte";
  import { accountLine } from "./connections";

  let {
    info,
    state,
    pluginName,
    language,
    sending,
    refusal,
    onlink,
    onunlink,
  }: {
    info: AccountInfo;
    state: AccountState;
    pluginName: string;
    language: Lang;
    sending: boolean;
    refusal: string | null;
    onlink: () => void;
    onunlink: () => void;
  } = $props();

  const line = $derived(accountLine(state));
  const linked = $derived(state.status === "linked");
  const pending = $derived(state.status === "authorizing");
  const id = $props.id();

  function act(action: () => void): () => void {
    return () => {
      if (!sending) action();
    };
  }
</script>

<section class="card" aria-labelledby="{id}-name">
  <div class="head">
    <h3 id="{id}-name">{localized(info.name, language)}</h3>
    <p class="description">{pluginName}</p>
    <p class="meta">{texts.connections.accountTag} · <span class:problem={line.problem} role="status">{line.text}</span></p>
  </div>
  <p class="scopes">{texts.connections.accountScopes(info.scopes.join(", "))}</p>
  {#if pending}
    <p class="hint">{texts.connections.authorizingHint}</p>
  {/if}
  <div class="actions">
    {#if linked || pending}
      <Button size="compact" aria-disabled={sending} onclick={act(onunlink)}>
        {pending ? texts.connections.cancel : texts.connections.disconnect}
      </Button>
    {:else}
      <Button variant="primary" size="compact" aria-disabled={sending} onclick={act(onlink)}>
        {state.status === "failed" ? texts.connections.retry : texts.connections.connect}
      </Button>
    {/if}
  </div>
  <p class="refusal" role="status">{refusal ?? ""}</p>
</section>

<style>
  .head {
    padding-bottom: var(--space-16);
    border-bottom: var(--stroke-hairline) solid var(--color-line-faint);
  }

  h3,
  p {
    margin: 0;
  }

  h3 {
    font-size: var(--text-heading);
    font-weight: var(--weight-semibold);
    line-height: var(--leading-title);
  }

  .description {
    margin-top: var(--space-4);
    font-size: var(--text-body);
    line-height: var(--leading-body);
    color: var(--color-text-soft);
  }

  .meta {
    margin-top: var(--space-4);
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  .scopes {
    padding-top: var(--space-16);
    font-size: var(--text-small);
    color: var(--color-text-soft);
  }

  .hint {
    padding-top: var(--space-8);
    font-size: var(--text-small);
    color: var(--color-accent);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-8);
    padding-top: var(--space-16);
  }

  .refusal {
    font-size: var(--text-small);
    color: var(--color-danger);
  }

  .refusal:not(:empty) {
    padding-top: var(--space-8);
  }

  .problem {
    color: var(--color-danger);
  }
</style>
