<script lang="ts">
  // The window that adds a connection (ADR-0103): one field for a service's
  // name or a server's address, then its rights, the sign-in in the browser
  // and how it ended. A name the catalogue does not hold is searched for
  // (`connection.search`, ADR-0140), and the server chosen is read before it
  // is shown. Connected, a known service offers a request
  // that « Essayer » sends. Nothing is recorded before « Se
  // connecter » (`connection.add`, then `connection.connect`). After a failure
  // « Réessayer » only connects; after a refused command it repeats that one.
  // « Annuler » and « Rouvrir la page » sign out first. Each step is a
  // component of `connect/`. Mounted while open: it opens modal,
  // and gives the focus back when it goes.
  import { tick, untrack } from "svelte";
  import { submitCommand } from "../bridge/journey";
  import type { Send } from "../bridge/send";
  import { refusal as submitRefusal } from "../fullscreen/answer/entry";
  import type { CatalogueEntry } from "../protocol/CatalogueEntry";
  import type { CatalogueId } from "../protocol/CatalogueId";
  import type { CommandError } from "../protocol/CommandError";
  import type { CommandOutcome } from "../protocol/CommandOutcome";
  import type { ConnectionFailure } from "../protocol/ConnectionFailure";
  import type { ConnectionId } from "../protocol/ConnectionId";
  import type { ConnectionInfo } from "../protocol/ConnectionInfo";
  import type { ConnectionState } from "../protocol/ConnectionState";
  import type { FoundServer } from "../protocol/FoundServer";
  import { texts } from "../texts";
  import Button from "../ui/Button.svelte";
  import Corners from "../ui/Corners.svelte";
  import Actions from "./connect/Actions.svelte";
  import AddedStep from "./connect/AddedStep.svelte";
  import AlertBox from "./connect/AlertBox.svelte";
  import ChooseStep from "./connect/ChooseStep.svelte";
  import FailureStep from "./connect/FailureStep.svelte";
  import FoundStep from "./connect/FoundStep.svelte";
  import { isOfficial, letterOf, signInName } from "./connect/server";
  import ReadyStep from "./connect/ReadyStep.svelte";
  import RightsStep from "./connect/RightsStep.svelte";
  import ServiceHeader from "./connect/ServiceHeader.svelte";
  import Spinner from "./connect/Spinner.svelte";
  import Trail from "./connect/Trail.svelte";
  import WaitingStep from "./connect/WaitingStep.svelte";
  import {
    addedAt,
    entryAt,
    following,
    isConnected,
    looksLikeAddress,
    NAME_MAX,
    proposal,
    proposedName,
    refusalOf,
    typedAddress,
    type Proposal,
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

  type View =
    | { kind: "choose" }
    | { kind: "reading" }
    | { kind: "searching"; typed: string }
    | { kind: "servers"; typed: string; servers: readonly FoundServer[] }
    | { kind: "found"; service: Service }
    | { kind: "unread"; title: string; advice: string | null; again: { run: () => void; label: string } | null }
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
  /** Why the core refused to connect or disconnect it, and what asks that again. */
  let refusal = $state.raw<{ why: string; again: () => void } | null>(null);
  /** The connection's state when its connect was asked. */
  let before = $state.raw<ConnectionState | null>(null);
  let reopening = $state(false);
  let box: HTMLDialogElement | undefined = $state();
  const id = $props.id();

  // The last address read or name searched, whose answer alone counts.
  let reading = 0;
  // The stop of the last search, which the next one waits for: the core would
  // stop a search that reached it first.
  let stopping: Promise<unknown> = Promise.resolve();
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

  // Each new screen takes the focus: its field, else its main button. The
  // wait takes it on the title: a second Enter after « Se connecter » must
  // not press « Annuler ».
  $effect(() => {
    const waiting = screen === "follow waiting";
    void tick().then(() => {
      const next =
        (waiting ? box?.querySelector<HTMLElement>("h2") : null) ??
        box?.querySelector<HTMLElement>("input") ??
        box?.querySelector<HTMLElement>("button.primary") ??
        box?.querySelector<HTMLElement>("button");
      untrack(() => next?.focus());
    });
  });

  function present(node: HTMLDialogElement) {
    const previous = document.activeElement;
    // Escape is this window's alone: the page's would leave the settings under
    // it. Its default stays, which sends `cancel`. Heard from `window`, since
    // the focus may have fallen to `body`; a key from another layer passes.
    const escape = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || !(event.target instanceof Node)) return;
      if (event.target === document.body || node.contains(event.target)) event.stopPropagation();
    };
    // A key held down on one screen must not press the next screen's button.
    // Stopped on the way down, before any step's own handler.
    const held = (event: KeyboardEvent) => {
      if (event.key !== "Enter" || !event.repeat) return;
      event.preventDefault();
      event.stopPropagation();
    };
    window.addEventListener("keydown", escape, true);
    node.addEventListener("keydown", held, true);
    node.showModal();
    return {
      destroy() {
        abandon();
        gone = true;
        window.removeEventListener("keydown", escape, true);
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

  /**
   * The browser closes a modal at a second Escape in a row, whatever
   * `oncancel` refused: a window the page still mounts opens again.
   */
  function closed(): void {
    if (!gone && box !== undefined && !box.open) box.showModal();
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

  /** Whatever is being read or searched for no longer counts, and the search stops. */
  function abandon(): void {
    reading += 1;
    if (view.kind === "searching") stopping = ask({ type: "connection.search_cancel" });
  }

  function home(): void {
    abandon();
    address = "";
    view = { kind: "choose" };
  }

  function edited(): void {
    abandon();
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
    if (url !== null) void read(url);
    else if (looksLikeAddress(typed)) view = { kind: "unread", title: dialog.badUrl, advice: null, again: null };
    else void search(typed);
  }

  async function search(typed: string): Promise<void> {
    abandon();
    const asked = reading;
    // No connection could bear a longer name.
    if ([...typed].length > NAME_MAX) {
      view = { ...nothing(typed), again: null };
      return;
    }
    view = { kind: "searching", typed };
    await stopping;
    if (asked !== reading) return;
    const outcome = await ask({ type: "connection.search", service: typed });
    if (asked !== reading) return;
    const again = { run: () => void search(typed), label: texts.connections.retry };
    if (outcome?.status !== "connection_search") {
      view = { kind: "unread", title: refusalOf(outcome), advice: dialog.unreadAdvice, again };
      return;
    }
    const { search: result } = outcome;
    switch (result.result) {
      case "found":
        if (result.servers.length === 1) void choose(typed, result.servers[0]);
        else view = { kind: "servers", typed, servers: result.servers };
        break;
      case "not_found":
        view = nothing(typed);
        break;
      case "registry_unreachable":
        view = {
          kind: "unread",
          title: heading(texts.connections.failures.unreachable),
          advice: texts.connections.adviceBeforeAdding.unreachable,
          again,
        };
        break;
      case "cancelled":
        view = { kind: "choose" };
        break;
    }
  }

  function nothing(typed: string) {
    return {
      kind: "unread" as const,
      title: dialog.nothing(typed),
      advice: dialog.nothingAdvice,
      again: { run: () => void search(typed), label: dialog.searchAgain },
    };
  }

  /** Shows the server found, read first so that the account it asks is known. */
  async function choose(typed: string, server: FoundServer): Promise<void> {
    const entry = entryAt(known, server.url);
    if (alreadyAdded(server.url, entry)) return;
    if (entry !== undefined) {
      view = { kind: "found", service: { kind: "known", entry } };
      return;
    }
    view = { kind: "searching", typed };
    await inspect(server.url, () => void choose(typed, server), true, (url, proposed) => {
      name = typed;
      view = {
        kind: "found",
        service: { kind: "found", url, proposal: proposed, server },
      };
    });
  }

  async function read(url: string): Promise<void> {
    const entry = entryAt(known, url);
    if (alreadyAdded(url, entry)) return;
    if (entry !== undefined) return rights({ kind: "known", entry });
    view = { kind: "reading" };
    await inspect(url, () => void read(url), false, (url, proposed) => {
      name = proposedName(url);
      rights({ kind: "typed", url, proposal: proposed });
    });
  }

  /** Reads the server at `url`; `show`s it when Jarvis can connect to it, else says why not. */
  async function inspect(
    url: string,
    again: () => void,
    searched: boolean,
    show: (url: string, proposed: Proposal) => void,
  ): Promise<void> {
    const asked = ++reading;
    const outcome = await ask({ type: "connection.inspect", url });
    if (asked !== reading) return;
    if (outcome?.status === "connection_metadata") {
      const { metadata } = outcome;
      const proposed = proposal(metadata);
      if (proposed.unsupported) view = { kind: "unsupported", name: proposedName(metadata.url) };
      else show(metadata.url, proposed);
    } else if (outcome?.status === "rejected" && failureOf(outcome.error) === "authorization_unsupported") {
      view = { kind: "unsupported", name: proposedName(url) };
    } else view = unread(again, outcome, searched);
  }

  function unread(run: () => void, outcome: CommandOutcome | null, searched: boolean): View {
    const again = { run, label: texts.connections.retry };
    const failure = outcome?.status === "rejected" ? failureOf(outcome.error) : null;
    if (failure === null) return { kind: "unread", title: refusalOf(outcome), advice: dialog.unreadAdvice, again };
    // A server found has no address the user typed, to check or to read anew.
    const unchecked = searched && failure === "not_mcp";
    return {
      kind: "unread",
      title: heading(texts.connections.failures[failure]),
      advice: unchecked ? dialog.unreadAdvice : texts.connections.adviceBeforeAdding[failure],
      again: failure === "not_mcp" && !searched ? { run, label: dialog.readAgain } : again,
    };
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
      added(entry?.id ?? null, found?.connection.name ?? entry?.name ?? name.trim(), twin.connectionId);
    } else problem = refusalOf(outcome);
  }

  function publisherOf(server: FoundServer): string | null {
    return server.publisher.length <= NAME_MAX ? server.publisher : null;
  }

  /** Sends `command`; `false`, with why on screen, when the core did not take it. */
  async function told(command: Parameters<Send>[0], again: () => void): Promise<boolean> {
    const outcome = await ask(command);
    if (outcome !== null && outcome.status !== "rejected") return true;
    refusal = { why: refusalOf(outcome), again };
    return false;
  }

  async function connect(connectionId: ConnectionId): Promise<void> {
    refusal = null;
    before = followed;
    await told({ type: "connection.connect", connectionId }, () => retry(connectionId));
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
  async function tryIt(example: string): Promise<string | null> {
    const command = submitCommand(example);
    if (command === null) return null;
    const outcome = await ask(command);
    // Closed while waiting: the user stays where they are.
    if (gone) return null;
    const why = outcome === null ? texts.entry.unreachable : submitRefusal(outcome);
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

<dialog bind:this={box} class="window" aria-labelledby="{id}-title" use:present {oncancel} onclose={closed}>
  <Corners />
  <h2 id="{id}-title" class="text-section" tabindex="-1">{dialog.title}</h2>
  <Trail {step} />

  {#if view.kind === "rights"}
    {@const service = view.service}
    <RightsStep {service} bind:name {working} {problem} onconnect={() => void add(service)} onback={home} />
  {:else if view.kind === "unsupported"}
    <ServiceHeader service={null} name={view.name} />
    <FailureStep
      title={heading(texts.connections.failures.authorization_unsupported)}
      advice={texts.connections.adviceBeforeAdding.authorization_unsupported}
      onanother={home}
      {onclose}
    />
  {:else if view.kind === "follow" && shown !== null}
    {@const service = view.service}
    {@const connection = view.info.connection}
    {@const catalogued = entryAt(known, connection.url)?.id ?? null}
    <ServiceHeader
      service={catalogued}
      name={connection.name}
      letter={service.kind === "found" ? letterOf(connection.name) : undefined}
    />
    {#if refusal !== null}
      <FailureStep
        title={heading(refusal.why)}
        advice={dialog.unreadAdvice}
        onretry={refusal.again}
        {onclose}
      />
    {:else if shown.kind === "connected"}
      <ReadyStep service={catalogued} name={connection.name} ontry={tryIt} onfinish={onclose} />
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
        who={signInName(service, connection.name)}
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
      invalid={view.kind === "unread"}
      onedit={edited}
      onpick={pick}
      onenter={entered}
      servers={view.kind === "servers" ? view.servers : null}
      onserver={(server) => view.kind === "servers" && void choose(view.typed, server)}
      children={view.kind === "choose" ? undefined : came}
    />
    {#if view.kind === "choose"}
      <Actions><Button onclick={onclose}>{dialog.close}</Button></Actions>
    {/if}
  {/if}
</dialog>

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
    <AlertBox title={view.title} advice={view.advice} />
    <Actions>
      {#if again !== null}
        <Button variant="primary" onclick={again.run}>{again.label}</Button>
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
