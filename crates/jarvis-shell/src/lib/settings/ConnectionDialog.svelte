<script lang="ts">
  // The window that adds a connection (ADR-0103): one field for a known
  // service's name or a server's address, then its rights, the sign-in in
  // the browser and how it ended. Nothing is recorded before « Se
  // connecter » (`connection.add`, then `connection.connect`); « Réessayer »
  // only connects, « Annuler » and « Rouvrir la page » sign out first. Each
  // step is a component of `connect/`. Mounted while open: it opens modal,
  // and gives the focus back when it goes.
  import { tick, untrack } from "svelte";
  import type { Send } from "../bridge/send";
  import type { CatalogueEntry } from "../protocol/CatalogueEntry";
  import type { CatalogueId } from "../protocol/CatalogueId";
  import type { CommandError } from "../protocol/CommandError";
  import type { CommandOutcome } from "../protocol/CommandOutcome";
  import type { ConnectionFailure } from "../protocol/ConnectionFailure";
  import type { ConnectionId } from "../protocol/ConnectionId";
  import type { ConnectionInfo } from "../protocol/ConnectionInfo";
  import type { ConnectionState } from "../protocol/ConnectionState";
  import { texts } from "../texts";
  import Button from "../ui/Button.svelte";
  import Corners from "../ui/Corners.svelte";
  import Actions from "./connect/Actions.svelte";
  import AddedStep from "./connect/AddedStep.svelte";
  import AlertBox from "./connect/AlertBox.svelte";
  import ChooseStep from "./connect/ChooseStep.svelte";
  import FailureStep from "./connect/FailureStep.svelte";
  import ReadyStep from "./connect/ReadyStep.svelte";
  import RightsStep from "./connect/RightsStep.svelte";
  import ServiceHeader from "./connect/ServiceHeader.svelte";
  import Spinner from "./connect/Spinner.svelte";
  import Trail from "./connect/Trail.svelte";
  import WaitingStep from "./connect/WaitingStep.svelte";
  import {
    addedAt,
    connectionRefusal,
    following,
    isConnected,
    looksLikeAddress,
    proposal,
    proposedName,
    typedAddress,
    type Proposal,
  } from "./connections";

  let {
    connections,
    states,
    send,
    reducedMotion = null,
    onadded,
    onshow,
    onclose,
  }: {
    /** The connections the page lists. */
    connections: readonly ConnectionInfo[];
    /** Each connection's last state, by id, as the store holds them. */
    states: Readonly<Record<ConnectionId, ConnectionState | null>>;
    send: Send;
    reducedMotion?: boolean | null;
    /** A connection was recorded: the page lists it and shows it. */
    onadded: (info: ConnectionInfo) => void;
    /** Shows the page of a connection already recorded. */
    onshow: (connectionId: ConnectionId) => void;
    onclose: () => void;
  } = $props();

  type Service = { kind: "known"; entry: CatalogueEntry } | { kind: "typed"; url: string; proposal: Proposal };

  type View =
    | { kind: "choose" }
    | { kind: "reading" }
    | { kind: "unknown"; typed: string }
    | { kind: "unread"; title: string; advice: string | null; again: { url: string; label: string } | null }
    | { kind: "added"; service: CatalogueId | null; name: string; connectionId: ConnectionId }
    | { kind: "rights"; service: Service }
    | { kind: "unsupported"; name: string }
    | { kind: "follow"; service: Service; info: ConnectionInfo };

  const dialog = texts.connections.dialog;

  let view = $state.raw<View>({ kind: "choose" });
  let address = $state("");
  let name = $state("");
  let known = $state.raw<readonly CatalogueEntry[]>([]);
  let working = $state(false);
  /** Why the connection could not be recorded. */
  let problem = $state<string | null>(null);
  /** Why the core refused to connect or disconnect it. */
  let refusal = $state<string | null>(null);
  /** The connection's state when its connect was asked. */
  let before = $state.raw<ConnectionState | null>(null);
  let reopening = $state(false);
  let box: HTMLDialogElement | undefined = $state();
  const id = $props.id();

  // The last address read, whose answer alone counts.
  let reading = 0;
  // The connect or reopen under way, which a cancel waits for.
  let connecting: Promise<void> = Promise.resolve();
  let cancelled = false;
  let gone = false;

  const followed = $derived(view.kind === "follow" ? (states[view.info.connection.id] ?? view.info.state) : null);
  const shown = $derived(followed === null ? null : following(followed, before, reopening));
  const step = $derived(
    view.kind === "rights" ? 1 : view.kind === "unsupported" ? 2 : shown === null ? 0 : shown.kind === "connected" ? 3 : 2,
  );
  const screen = $derived(`${view.kind} ${refusal === null ? (shown?.kind ?? "") : "refused"}`);

  // Each new screen takes the focus: its field, else its main button.
  $effect(() => {
    void screen;
    void tick().then(() => {
      const next =
        box?.querySelector<HTMLElement>("input") ??
        box?.querySelector<HTMLElement>("button.primary") ??
        box?.querySelector<HTMLElement>("button");
      untrack(() => next?.focus());
    });
  });

  function present(node: HTMLDialogElement) {
    const previous = document.activeElement;
    // A key held down on one screen must not press the next screen's button.
    // Stopped on the way down, before any step's own handler.
    const held = (event: KeyboardEvent) => {
      if (event.key !== "Enter" || !event.repeat) return;
      event.preventDefault();
      event.stopPropagation();
    };
    node.addEventListener("keydown", held, true);
    node.showModal();
    return {
      destroy() {
        gone = true;
        node.removeEventListener("keydown", held, true);
        if (node.open) node.close();
        if (previous instanceof HTMLElement && previous.isConnected) previous.focus({ preventScroll: true });
      },
    };
  }

  /** Escape: as « Annuler » while the connection is under way, else it closes, but not while adding. */
  function oncancel(event: Event): void {
    event.preventDefault();
    if (view.kind === "rights" && working) return;
    if (shown?.kind === "waiting" && refusal === null) void cancel();
    else onclose();
  }

  /** Sends `command`; `null` when it never reached the core. */
  async function ask(command: Parameters<Send>[0]): Promise<CommandOutcome | null> {
    try {
      return await send(command);
    } catch {
      return null;
    }
  }

  // Without the catalogue the window still adds a server by its address.
  void ask({ type: "connection.catalogue" }).then((outcome) => {
    if (outcome?.status === "connection_catalogue") known = outcome.entries;
  });

  function home(): void {
    reading += 1;
    address = "";
    view = { kind: "choose" };
  }

  function edited(): void {
    reading += 1;
    view = { kind: "choose" };
  }

  function rights(service: Service): void {
    problem = null;
    view = { kind: "rights", service };
  }

  function added(service: CatalogueId | null, name: string, connectionId: ConnectionId): void {
    view = { kind: "added", service, name, connectionId };
  }

  function pick(entry: CatalogueEntry): void {
    const existing = addedAt(connections, entry.url);
    if (existing !== null) added(entry.id, existing.connection.name, existing.connection.id);
    else rights({ kind: "known", entry });
  }

  function entered(typed: string): void {
    if (view.kind === "added") return show(view.connectionId);
    const url = typedAddress(typed);
    if (url !== null) void read(url);
    else if (looksLikeAddress(typed)) view = { kind: "unread", title: dialog.badUrl, advice: null, again: null };
    else view = { kind: "unknown", typed };
  }

  async function read(url: string): Promise<void> {
    const existing = addedAt(connections, url);
    const entry = known.find((one) => one.url === url);
    if (existing !== null) return added(entry?.id ?? null, existing.connection.name, existing.connection.id);
    if (entry !== undefined) return rights({ kind: "known", entry });
    const asked = ++reading;
    view = { kind: "reading" };
    const outcome = await ask({ type: "connection.inspect", url });
    if (asked !== reading) return;
    if (outcome?.status === "connection_metadata") {
      const { metadata } = outcome;
      const found = proposal(metadata);
      name = proposedName(metadata.url);
      if (found.unsupported) view = { kind: "unsupported", name };
      else rights({ kind: "typed", url: metadata.url, proposal: found });
    } else if (outcome?.status === "rejected" && failureOf(outcome.error) === "authorization_unsupported") {
      view = { kind: "unsupported", name: proposedName(url) };
    } else view = unread(url, outcome);
  }

  function unread(url: string, outcome: CommandOutcome | null): View {
    const again = { url, label: texts.connections.retry };
    const error: CommandError | null = outcome?.status === "rejected" ? outcome.error : null;
    if (error?.code !== "connection_failed") {
      const title =
        outcome === null
          ? texts.connections.refused.unreachable
          : error === null
            ? texts.connections.refused.other
            : connectionRefusal(error);
      return { kind: "unread", title, advice: dialog.unreadAdvice, again };
    }
    const title = heading(texts.connections.failures[error.failure]);
    if (error.failure === "not_mcp") {
      return { kind: "unread", title, advice: dialog.notMcpAdvice, again: { url, label: dialog.readAgain } };
    }
    // Nothing is added yet: only the advice that holds before that applies.
    const holds = ["unreachable", "client_missing", "timed_out"].includes(error.failure);
    return { kind: "unread", title, advice: holds ? texts.connections.advice[error.failure] : dialog.unreadAdvice, again };
  }

  function failureOf(error: CommandError): ConnectionFailure | null {
    return error.code === "connection_failed" ? error.failure : null;
  }

  /** A failure's sentence as a title. */
  function heading(sentence: string): string {
    return sentence.replace(/\.$/, "");
  }

  async function add(service: Service): Promise<void> {
    if (working) return;
    working = true;
    problem = null;
    const outcome = await ask(
      service.kind === "known"
        ? {
            type: "connection.add",
            name: service.entry.name,
            url: service.entry.url,
            publisher: service.entry.publisher,
          }
        : { type: "connection.add", name: name.trim(), url: service.url, publisher: null },
    );
    working = false;
    const recorded = outcome?.status === "connection" ? outcome.connection : null;
    if (recorded !== null) onadded(recorded);
    // The page went away: nothing to connect.
    if (gone) return;
    if (recorded !== null) {
      refusal = null;
      view = { kind: "follow", service, info: recorded };
      connecting = connect(recorded.connection.id);
    } else if (outcome?.status === "rejected" && outcome.error.code === "connection_exists") {
      // Added since the page read its list: by Jarvis, say.
      const entry = service.kind === "known" ? service.entry : null;
      added(entry?.id ?? null, entry?.name ?? name.trim(), outcome.error.connectionId);
    } else {
      problem =
        outcome === null
          ? texts.connections.refused.unreachable
          : outcome.status === "rejected"
            ? connectionRefusal(outcome.error)
            : texts.connections.refused.other;
    }
  }

  /** Sends `command`; `false`, with why on screen, when the core did not take it. */
  async function told(command: Parameters<Send>[0]): Promise<boolean> {
    const outcome = await ask(command);
    if (outcome === null) refusal = texts.connections.refused.unreachable;
    else if (outcome.status === "rejected") refusal = connectionRefusal(outcome.error);
    else return true;
    return false;
  }

  async function connect(connectionId: ConnectionId): Promise<void> {
    refusal = null;
    before = followed;
    await told({ type: "connection.connect", connectionId });
  }

  function retry(connectionId: ConnectionId): void {
    cancelled = false;
    connecting = connect(connectionId);
  }

  function reopen(connectionId: ConnectionId): void {
    if (working) return;
    working = true;
    reopening = true;
    connecting = (async () => {
      if ((await told({ type: "connection.disconnect", connectionId })) && !cancelled && !gone) {
        await connect(connectionId);
      }
      reopening = false;
      working = false;
    })();
  }

  /** Stops the wait for good, then closes. */
  async function cancel(): Promise<void> {
    if (view.kind !== "follow" || cancelled) return;
    const connectionId = view.info.connection.id;
    cancelled = true;
    await connecting;
    if (await told({ type: "connection.disconnect", connectionId })) onclose();
    else cancelled = false;
  }

  function show(connectionId: ConnectionId): void {
    onshow(connectionId);
    onclose();
  }

  function isOn(connectionId: ConnectionId): boolean {
    const state = states[connectionId] ?? connections.find((info) => info.connection.id === connectionId)?.state;
    return state !== undefined && isConnected(state);
  }
</script>

<dialog bind:this={box} class="window" aria-labelledby="{id}-title" use:present {oncancel}>
  <Corners />
  <h2 id="{id}-title" class="text-section">{dialog.title}</h2>
  <Trail {step} />

  {#if view.kind === "rights"}
    {@const service = view.service}
    <RightsStep {service} bind:name {working} {problem} onconnect={() => void add(service)} onback={home} />
  {:else if view.kind === "unsupported"}
    <ServiceHeader service={null} name={view.name} />
    <FailureStep
      title={heading(texts.connections.failures.authorization_unsupported)}
      advice={dialog.unsupportedAdvice}
      onanother={home}
      {onclose}
    />
  {:else if view.kind === "follow" && shown !== null}
    {@const service = view.service}
    {@const connection = view.info.connection}
    <ServiceHeader service={service.kind === "known" ? service.entry.id : null} name={connection.name} />
    {#if refusal !== null}
      <FailureStep
        title={heading(refusal)}
        advice={dialog.unreadAdvice}
        onretry={() => retry(connection.id)}
        {onclose}
      />
    {:else if shown.kind === "connected"}
      <ReadyStep tools={shown.tools} onfinish={onclose} />
    {:else if shown.kind === "failed"}
      {@const unsupported = shown.failure === "authorization_unsupported"}
      <FailureStep
        title={heading(texts.connections.failures[shown.failure])}
        advice={texts.connections.advice[shown.failure]}
        onretry={unsupported ? null : () => retry(connection.id)}
        onanother={unsupported ? home : null}
        {onclose}
      />
    {:else}
      <WaitingStep
        who={service.kind === "known" ? service.entry.publisher : connection.name}
        signingIn={shown.signingIn}
        {working}
        {reducedMotion}
        onreopen={() => reopen(connection.id)}
        oncancel={() => void cancel()}
      />
    {/if}
  {:else}
    <ChooseStep
      bind:value={address}
      entries={known}
      {connections}
      invalid={view.kind === "unknown" || view.kind === "unread"}
      onedit={edited}
      onpick={pick}
      onenter={entered}
      children={view.kind === "choose" ? undefined : came}
    />
  {/if}
</dialog>

{#snippet came()}
  {#if view.kind === "reading"}
    <Spinner text={dialog.reading} {reducedMotion} />
    <Actions><Button onclick={edited}>{dialog.stop}</Button></Actions>
  {:else if view.kind === "unknown"}
    <AlertBox title={dialog.unknown(view.typed)} advice={dialog.unknownAdvice} />
    <Actions><Button onclick={onclose}>{dialog.close}</Button></Actions>
  {:else if view.kind === "unread"}
    {@const again = view.again}
    <AlertBox title={view.title} advice={view.advice} />
    <Actions>
      {#if again !== null}
        <Button variant="primary" onclick={() => void read(again.url)}>{again.label}</Button>
      {/if}
      <Button onclick={onclose}>{dialog.close}</Button>
    </Actions>
  {:else if view.kind === "added"}
    {@const connectionId = view.connectionId}
    <AddedStep
      service={view.service}
      name={view.name}
      connected={isOn(connectionId)}
      onshow={() => show(connectionId)}
      onanother={home}
    />
  {/if}
{/snippet}

<style>
  .window {
    position: fixed;
    box-sizing: border-box;
    width: min(520px, calc(100vw - 2 * var(--space-24)));
    max-height: calc(100vh - 2 * var(--space-24));
    overflow: auto;
    padding: var(--space-24);
    color: var(--color-text);
    background: var(--color-panel-glass);
    border: var(--stroke-hairline) solid var(--color-line);
    box-shadow: var(--shadow-glow);
  }

  .window::backdrop {
    background: var(--color-scrim);
  }

  .window[open] {
    display: flex;
    flex-direction: column;
    gap: var(--space-16);
  }

  h2 {
    margin: 0;
    line-height: var(--leading-title);
  }
</style>
