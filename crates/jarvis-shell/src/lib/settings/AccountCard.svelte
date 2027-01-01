<script lang="ts">
  // What a plugin account's line opens in « Fonctions », under Connexions:
  // the plugin that declares it, the scopes it asks and its state; it is
  // linked or unlinked here, the service's page opening in the browser.
  import type { AccountInfo } from "../protocol/AccountInfo";
  import type { AccountState } from "../protocol/AccountState";
  import type { Lang } from "../protocol/Lang";
  import { localized } from "../localized";
  import { texts } from "../texts";
  import Button from "../ui/Button.svelte";
  import Message from "../ui/Message.svelte";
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

  function act(action: () => void): () => void {
    return () => {
      if (!sending) action();
    };
  }
</script>

<section class="card" aria-label={localized(info.name, language)}>
  <div class="head">
    <p class="description text-body">{pluginName}</p>
    <p class="meta text-caption">{texts.connections.accountTag} · <Message as="span" tone={line.problem ? "error" : "neutral"} role="status">{line.text}</Message></p>
  </div>
  {#if info.summary}
    <p class="summary text-body">{localized(info.summary, language)}</p>
  {/if}
  <p class="scopes text-caption">{texts.connections.accountScopes(info.scopes.join(", "))}</p>
  {#if pending}
    <p class="hint text-caption">{texts.connections.authorizingHint}</p>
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
  <Message tone="error" class="account-refusal" role="status">{refusal ?? ""}</Message>
</section>

<style>
  .head {
    padding-bottom: var(--space-16);
    border-bottom: var(--stroke-hairline) solid var(--color-line-faint);
  }

  p {
    margin: 0;
  }

  .description {
    margin-top: var(--space-4);
    color: var(--color-text-soft);
  }

  .meta {
    margin-top: var(--space-4);
    color: var(--color-text-muted);
  }

  .summary {
    padding-top: var(--space-16);
    color: var(--color-text-soft);
  }

  .scopes {
    padding-top: var(--space-16);
    color: var(--color-text-soft);
  }

  .hint {
    padding-top: var(--space-8);
    color: var(--color-accent);
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-8);
    padding-top: var(--space-16);
  }

  :global(.account-refusal:not(:empty)) {
    padding-top: var(--space-8);
  }
</style>
