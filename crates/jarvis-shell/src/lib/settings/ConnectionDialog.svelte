<script lang="ts">
  // The window that adds a connection (ADR-0238): one field for a service's
  // name or a server's address, then its rights, the sign-in in the browser
  // and how it ended. A name the catalogue does not hold is searched for
  // (`connection.search`, ADR-0238), and the server chosen is read before it
  // is shown. Connected, a known service offers a request
  // that « Essayer » sends. Nothing is recorded before « Se
  // connecter » (`connection.add`, then `connection.connect`). After a failure
  // « Réessayer » only connects; after a refused command it repeats that one.
  // « Annuler » and « Rouvrir la page » sign out first. A program installed on
  // the computer has its own form (`connection.add_local`, ADR-0238), which a
  // known program fills (`connect/programs.ts`); after its
  // failure, « Changer le programme » removes it and shows the form again.
  // Each step is a
  // component of `connect/`. Mounted while open, in a modal `ui/Dialog`.
  import { onDestroy, tick, untrack } from "svelte";
  import type { Send } from "../bridge/send";
  import { refusal as submitRefusal } from "../fullscreen/answer/entry";
  import type { CatalogueEntry } from "../protocol/CatalogueEntry";
  import type { CatalogueId } from "../protocol/CatalogueId";
  import type { CommandOutcome } from "../protocol/CommandOutcome";
  import type { ConnectionId } from "../protocol/ConnectionId";
  import type { ConnectionInfo } from "../protocol/ConnectionInfo";
  import type { ConnectionState } from "../protocol/ConnectionState";
  import type { FoundServer } from "../protocol/FoundServer";
  import { type Sentence, texts } from "../texts";
  import Button from "../ui/Button.svelte";
  import Dialog from "../ui/Dialog.svelte";
  import WindowHeader from "../ui/WindowHeader.svelte";
  import Actions from "./connect/Actions.svelte";
  import AddedStep from "./connect/AddedStep.svelte";
  import Message from "../ui/Message.svelte";
  import ChooseStep from "./connect/ChooseStep.svelte";
  import FailureStep from "./connect/FailureStep.svelte";
  import FoundStep from "./connect/FoundStep.svelte";
  import { emptyDraft, readDraft, type LocalProblem } from "./connect/local";
  import LocalStep from "./connect/LocalStep.svelte";
  import { addedProgram, programDraft, type KnownProgram } from "./connect/programs";
  import { isOfficial, letterOf, signInName } from "./connect/server";
  import ReadyStep from "./connect/ReadyStep.svelte";
  import RightsStep from "./connect/RightsStep.svelte";
  import ServiceHeader from "./connect/ServiceHeader.svelte";
  import Spinner from "./connect/Spinner.svelte";
  import Trail from "./connect/Trail.svelte";
  import WaitingStep from "./connect/WaitingStep.svelte";
  import { createLookup, heading } from "./connect/lookup";
  import type { View } from "./connect/view";
  import {
    addedAt,
    adviceText,
    connectionText,
    entryAt,
    failureText,
    following,
    type Following,
    isConnected,
    looksLikeAddress,
    refusalOf,
    typedAddress,
    type Service,
  } from "./connections";

  let {
    connections,
    states,
    send,
    reducedMotion = null,
    onadded,
    onshow,
    onconversation,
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
    /** Shows the conversation, once Jarvis took the example. */
    onconversation: () => void;
    onclose: () => void;
  } = $props();

  const dialog = texts.connections.dialog;

  let view = $state.raw<View>({ kind: "choose" });
  let address = $state("");
  let name = $state("");
  let known = $state.raw<readonly CatalogueEntry[]>([]);
  let working = $state(false);
  /** Why the connection could not be recorded. */
  let problem = $state<Sentence | null>(null);
  /** Why the core refused to connect or disconnect it, and what asks that again. */
  let refusal = $state.raw<{ why: Sentence; again: () => void } | null>(null);
  /** The connection's state when its connect was asked. */
  let before = $state.raw<ConnectionState | null>(null);
  let reopening = $state(false);
  /** The form of a local program, kept while the window is open. */
  let draft = $state(emptyDraft());
  let localProblem = $state.raw<LocalProblem | null>(null);
  /** The failure kept on screen while its program is removed. */
  let held = $state.raw<Following | null>(null);
  let box: HTMLDialogElement | undefined = $state();
  /** What scrolls between the header and the actions. */
  let content: HTMLElement | undefined = $state();
  const id = $props.id();

  // The connect or reopen under way, which a cancel waits for.
  let connecting: Promise<void> = Promise.resolve();
  let cancelled = false;
  let gone = false;

  const followed = $derived.by(() => {
    if (view.kind !== "follow") return null;
    const { connection, state } = view.info;
    return states[connection.id] ?? connections.find((info) => info.connection.id === connection.id)?.state ?? state;
  });
  // The removal publishes « disconnected » before it answers, which reads as a wait.
  const shown = $derived(held ?? (followed === null ? null : following(followed, before, reopening)));
  const step = $derived(
    view.kind === "rights" ? 1 : view.kind === "unsupported" ? 2 : shown === null ? 0 : shown.kind === "connected" ? 3 : 2,
  );
  // Rights and program forms: nothing closes them while the connection is added.
  const adding = $derived((view.kind === "rights" || view.kind === "local") && working);
  const screen = $derived(`${view.kind} ${refusal === null ? (shown?.kind ?? "") : "refused"}`);

  // Each new screen starts at its top and takes the focus: its field, else its
  // main button. The wait takes it on the title: a second Enter after « Se connecter » must
  // not press « Annuler ».
  $effect(() => {
    const waiting = screen === "follow waiting";
    void tick().then(() => {
      // One area scrolls every step: the last one's offset would hide a header.
      if (content) content.scrollTop = 0;
      // A card that waits keeps the focus it took.
      if (document.activeElement?.closest("[data-approval-card]")) return;
      const next =
        (waiting ? box?.querySelector<HTMLElement>("h2") : null) ??
        box?.querySelector<HTMLElement>("input") ??
        box?.querySelector<HTMLElement>("button.primary") ??
        box?.querySelector<HTMLElement>("button:not(.close)");
      untrack(() => next?.focus());
    });
  });

  onDestroy(() => {
    lookup.abandon();
    gone = true;
  });

  /** Escape or the cross: as « Annuler » while the connection is under way, else it closes, but not while adding. */
  function dismiss(): void {
    if (adding) return;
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

  const lookup = createLookup({
    ask,
    show: (next) => (view = next),
    named: (proposed) => (name = proposed),
    rights,
    known: () => known,
    alreadyAdded,
  });

  // Without the catalogue the window still adds a server by its address.
  void ask({ type: "connection.catalogue" }).then((outcome) => {
    if (outcome?.status === "connection_catalogue") known = outcome.entries;
  });

  function home(): void {
    lookup.abandon();
    address = "";
    view = { kind: "choose" };
  }

  function edited(): void {
    lookup.abandon();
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

  /** Shows the way to the page of the connection already at `url`, if there is one. */
  function alreadyAdded(url: string, entry: CatalogueEntry | undefined): boolean {
    const existing = addedAt(connections, url);
    if (existing !== null) added(entry?.id ?? null, existing.connection.name, existing.connection.id);
    return existing !== null;
  }

  function entered(typed: string): void {
    if (view.kind === "added") return show(view.connectionId);
    if (view.kind === "searching") return;
    // Enter never passes the warning of another server than the service's.
    if (view.kind === "found") {
      if (isOfficial(view.service)) rights(view.service);
      return;
    }
    const url = typedAddress(typed);
    if (url !== null) void lookup.read(url);
    else if (looksLikeAddress(typed)) view = { kind: "unread", title: () => dialog.badUrl, advice: null, again: null };
    else void lookup.search(typed);
  }

  async function add(service: Service): Promise<void> {
    if (working) return;
    working = true;
    problem = null;
    const outcome = await ask(
      service.kind === "known"
        ? {
            type: "connection.add",
            name: service.entry.connectionName,
            url: service.entry.url,
            publisher: service.entry.publisher,
          }
        : {
            type: "connection.add",
            name: name.trim(),
            url: service.url,
            // The domain the registry checked; none when the user gave the address.
            publisher: service.kind === "found" ? publisherOf(service.server) : null,
          },
    );
    // Added since the page read its list, by Jarvis say: its name is read again.
    const twin = outcome?.status === "rejected" && outcome.error.code === "connection_exists" ? outcome.error : null;
    const listed = twin === null ? null : await ask({ type: "connection.list" });
    working = false;
    const recorded = outcome?.status === "connection" ? outcome.connection : null;
    if (recorded !== null) onadded(recorded);
    // The page went away: nothing to connect.
    if (gone) return;
    if (recorded !== null) {
      view = { kind: "follow", service, info: recorded };
      connecting = connect(recorded.connection.id);
    } else if (twin !== null) {
      const entry = service.kind === "known" ? service.entry : null;
      const found =
        listed?.status === "connections"
          ? listed.connections.find((info) => info.connection.id === twin.connectionId)
          : undefined;
      added(entry?.id ?? null, found?.connection.name ?? entry?.connectionName ?? name.trim(), twin.connectionId);
    } else problem = () => refusalOf(outcome);
  }

  function local(): void {
    lookup.abandon();
    localProblem = null;
    view = { kind: "local" };
  }

  /** The form filled with a known program: « Ajouter » sends it as a typed one. */
  function program(known: KnownProgram): void {
    const existing = addedProgram(connections, known);
    if (existing !== null) return added(null, existing.connection.name, existing.connection.id);
    draft = programDraft(known);
    local();
  }

  async function addLocal(): Promise<void> {
    if (working) return;
    const read = readDraft(draft);
    if ("problem" in read) {
      localProblem = { kind: read.problem };
      return;
    }
    working = true;
    localProblem = null;
    const outcome = await ask(read.command);
    working = false;
    const recorded = outcome?.status === "connection" ? outcome.connection : null;
    if (recorded !== null) onadded(recorded);
    if (gone) return;
    if (recorded !== null) {
      view = { kind: "follow", service: null, info: recorded };
      connecting = connect(recorded.connection.id);
    } else if (outcome?.status === "rejected" && outcome.error.code === "connection_exists") {
      localProblem = { kind: "exists", connectionId: outcome.error.connectionId };
    } else localProblem = { kind: "refused", outcome };
  }

  /** Removes the program that failed, then shows its form as typed. */
  async function change(connectionId: ConnectionId): Promise<void> {
    if (working) return;
    working = true;
    held = shown;
    await connecting;
    const removed = await told({ type: "connection.remove", connectionId }, () => void change(connectionId));
    held = null;
    working = false;
    if (!removed) return;
    refusal = null;
    local();
  }

  function publisherOf(server: FoundServer): string | null {
    return connectionText(server.publisher);
  }

  /** Sends `command`; `false`, with why on screen, when the core did not take it. */
  async function told(command: Parameters<Send>[0], again: () => void): Promise<boolean> {
    const outcome = await ask(command);
    if (outcome !== null && outcome.status !== "rejected") return true;
    refusal = { why: () => refusalOf(outcome), again };
    return false;
  }

  async function connect(connectionId: ConnectionId): Promise<void> {
    refusal = null;
    before = followed;
    await told({ type: "connection.connect", connectionId }, () => retry(connectionId));
  }

  function retry(connectionId: ConnectionId): void {
    // Nothing to connect while the program is being removed.
    if (held !== null) return;
    cancelled = false;
    connecting = connect(connectionId);
  }

  function reopen(connectionId: ConnectionId): void {
    if (working) return;
    working = true;
    reopening = true;
    connecting = (async () => {
      const signedOut = await told({ type: "connection.disconnect", connectionId }, () => reopen(connectionId));
      if (signedOut && !cancelled && !gone) {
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
    if (await told({ type: "connection.disconnect", connectionId }, () => void cancel())) onclose();
    else cancelled = false;
  }

  /** Sends the example, then leaves for the conversation; else why Jarvis did not take it. */
  async function tryIt(example: string): Promise<Sentence | null> {
    const text = example.trim();
    if (text === "") return null;
    const outcome = await ask({ type: "turn.submit", text, attachments: null });
    // Closed while waiting: the user stays where they are.
    if (gone) return null;
    const why: Sentence | null =
      outcome === null
        ? () => texts.entry.unreachable
        : submitRefusal(outcome) === null
          ? null
          : () => submitRefusal(outcome) ?? "";
    if (why === null) {
      onclose();
      onconversation();
    }
    return why;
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

<Dialog modal bind:element={box} class="window frame-window bracketed" aria-labelledby="{id}-title" onclose={dismiss}>
  <div class="head">
    <WindowHeader
      title={dialog.title}
      titleId="{id}-title"
      eyebrow={dialog.eyebrow}
      close={{ label: dialog.close, onclick: dismiss, disabled: adding }}
    />
    <Trail {step} />
  </div>
  <div class="content" bind:this={content}>

    {#if view.kind === "rights"}
      {@const service = view.service}
      <RightsStep {service} bind:name {working} problem={problem?.() ?? null} onconnect={() => void add(service)} onback={home} />
    {:else if view.kind === "unsupported"}
      <ServiceHeader icon={null} name={view.name} />
      <FailureStep
        title={heading(texts.connections.failures.authorization_unsupported)}
        advice={texts.connections.adviceBeforeAdding.authorization_unsupported}
        onanother={home}
        {onclose}
      />
    {:else if view.kind === "follow" && shown !== null}
      {@const service = view.service}
      {@const connection = view.info.connection}
      {@const catalogued = connection.kind === "online" ? (entryAt(known, connection.url) ?? null) : null}
      <ServiceHeader
        icon={catalogued?.icon ?? null}
        name={connection.name}
        letter={service === null || service.kind === "found" ? letterOf(connection.name) : undefined}
      />
      {#if refusal !== null}
        <FailureStep
          title={heading(refusal.why())}
          advice={dialog.unreadAdvice}
          onretry={refusal.again}
          {onclose}
        />
      {:else if shown.kind === "connected"}
        <ReadyStep example={catalogued?.example ?? null} name={connection.name} ontry={tryIt} onfinish={onclose} />
      {:else if shown.kind === "failed"}
        {@const unsupported = shown.failure === "authorization_unsupported"}
        {@const program = connection.kind === "local"}
        <FailureStep
          title={heading(failureText(shown.failure, program))}
          advice={adviceText(shown.failure, program)}
          onretry={unsupported ? null : () => retry(connection.id)}
          onanother={program ? () => void change(connection.id) : unsupported ? home : null}
          anotherLabel={program ? texts.connections.local.change : undefined}
          {onclose}
        />
      {:else}
        <WaitingStep
          who={service === null ? connection.name : signInName(service, connection.name)}
          signingIn={shown.signingIn}
          {working}
          {reducedMotion}
          onreopen={() => reopen(connection.id)}
          oncancel={() => void cancel()}
        />
      {/if}
    {:else if view.kind === "local"}
      <LocalStep
        bind:draft
        {working}
        problem={localProblem}
        {reducedMotion}
        onadd={() => void addLocal()}
        onshow={show}
        onback={home}
      />
    {:else}
      <ChooseStep
        bind:value={address}
        entries={known}
        {connections}
        invalid={view.kind === "unread"}
        onedit={edited}
        onpick={pick}
        onprogram={program}
        onenter={entered}
        servers={view.kind === "servers" ? view.servers : null}
        onserver={(server) => view.kind === "servers" && void lookup.choose(view.typed, server)}
        children={view.kind === "choose" ? undefined : came}
      />
      {#if view.kind === "choose"}
        <Actions>
          <Button onclick={local}>{texts.connections.local.open}</Button>
          <Button onclick={onclose}>{dialog.close}</Button>
        </Actions>
      {/if}
    {/if}
  </div>
</Dialog>

{#snippet came()}
  {#if view.kind === "reading"}
    <Spinner text={dialog.reading} {reducedMotion} />
    <Actions><Button onclick={home}>{dialog.stop}</Button></Actions>
  {:else if view.kind === "searching"}
    <Spinner text={dialog.searching(view.typed)} {reducedMotion} />
    <Actions><Button onclick={home}>{dialog.stop}</Button></Actions>
  {:else if view.kind === "servers"}
    <Actions>
      <Button onclick={home}>{dialog.searchOther}</Button>
      <Button onclick={onclose}>{dialog.close}</Button>
    </Actions>
  {:else if view.kind === "found"}
    {@const service = view.service}
    <FoundStep {service} {name} onproceed={() => rights(service)} onanother={home} />
  {:else if view.kind === "unread"}
    {@const again = view.again}
    <Message boxed tone="error" role="alert" advice={view.advice?.() ?? null}>{view.title()}</Message>
    <Actions>
      {#if again !== null}
        <Button variant="primary" onclick={again.run}>{again.label()}</Button>
      {/if}
      <Button onclick={onclose}>{dialog.close}</Button>
    </Actions>
  {:else if view.kind === "added"}
    {@const connectionId = view.connectionId}
    {@const service = view.service}
    {@const addedIcon =
      service === null ? null : (known.find((entry) => entry.id === service)?.icon ?? null)}
    <AddedStep
      icon={addedIcon}
      name={view.name}
      connected={isOn(connectionId)}
      onshow={() => show(connectionId)}
      onanother={home}
    />
  {/if}
{/snippet}

<style>
  /* One size for every step, so neither the title nor the actions move:
     what a step holds scrolls between them. */
  :global(dialog.window) {
    width: min(var(--size-dialog), calc(100vw - 2 * var(--space-24)));
    height: min(var(--size-dialog-height), calc(100vh - 2 * var(--space-24)));
  }

  .head,
  .content {
    display: flex;
    flex-direction: column;
    gap: var(--space-16);
    padding: var(--space-24) var(--space-24) 0;
  }

  /* The foot is the actions' padding: they stay at the bottom while a step
     scrolls, and a focused field stops above them. */
  .content {
    --foot-room: calc(var(--target-compact) + var(--space-48));
    flex: 1;
    min-height: 0;
    overflow: auto;
    padding-top: var(--space-16);
    scroll-padding-bottom: var(--foot-room);
  }

  /* The actions are always in view: that room must not apply to them, or
     focusing one scrolls the step past its header. */
  .content > :global(.foot > *) {
    scroll-margin-bottom: calc(-1 * var(--foot-room));
  }

  /* A step with no actions yet keeps the same foot. */
  .content::after {
    content: "";
    flex: none;
    height: var(--space-8);
  }

  .content:has(> :global(.foot))::after {
    display: none;
  }

  .content > :global(*) {
    flex-shrink: 0;
  }
</style>
