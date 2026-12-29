<script lang="ts">
  // « Mémoire » (mockup `EcouteMemoire`, right column): what Jarvis
  // keeps from one conversation to the next, all on this computer. « Se
  // souvenir de mes demandes » (`CoreSettings::memory`) is sent whole with
  // `settings.update`, shown until a newer revision; the items come from
  // `memory.list`, newest first and by page, are corrected in place by
  // `memory.update` (« Modifier »: Entrée saves, Échap cancels), and are erased
  // by `memory.forget` and — once the confirmation is accepted — `memory.clear`.
  // The screen follows the core: it counts the items it listed against the
  // total the core gives, and a refusal leaves the screen as the core has it.
  // Nothing is decided here.
  import { tick, untrack } from "svelte";
  import type { Send } from "../bridge/send";
  import type { Clock } from "../clock";
  import type { CommandOutcome } from "../protocol/CommandOutcome";
  import type { CoreSettings } from "../protocol/CoreSettings";
  import type { MemoryCursor } from "../protocol/MemoryCursor";
  import type { MemoryId } from "../protocol/MemoryId";
  import type { MemoryItem } from "../protocol/MemoryItem";
  import type { HudState } from "../stores/hud";
  import { type Sentence, texts } from "../texts";
  import Button from "../ui/Button.svelte";
  import Checkbox from "../ui/Checkbox.svelte";
  import SettingRow from "../ui/SettingRow.svelte";
  import TextField from "../ui/TextField.svelte";
  import { focusAfterRemoval } from "./focus";
  import { newest } from "./revision";
  import { countLabel, itemLabel, MEMORY_PAGE_SIZE, memoryRefusal, procedureTask, rememberedLabel, settingRefusal } from "./memory";

  let { hud, send, clock }: { hud: HudState; send: Send; clock: Clock } = $props();

  type Loaded = { kind: "loading" } | { kind: "failed" } | { kind: "ready"; settings: CoreSettings };
  type Page = "loading" | "ready" | "failed";

  let loaded = $state<Loaded>({ kind: "loading" });
  let items = $state<MemoryItem[]>([]);
  /** How many items the core holds in all, not how many are listed. */
  let total = $state(0);
  /** Where the next page starts; `null` once the last one is listed. */
  let next = $state<MemoryCursor | null>(null);
  let page = $state<Page>("loading");
  let moreBusy = $state(false);
  let moreFailed = $state(false);
  /** The setting sent and accepted, shown until the core reports a newer revision. */
  let asked = $state<{ memory: boolean; revision: number } | null>(null);
  /** Bumped to draw the checkbox again from the core's value after a refusal. */
  let resets = $state(0);
  /** The last change or refusal, read by a screen reader. */
  let announced = $state<Sentence | null>(null);
  let confirming = $state(false);
  let clearing = $state(false);
  /** The item being corrected, if one is. */
  let editing = $state<MemoryId | null>(null);
  /** The text typed for it, and why the core refused it. */
  let draft = $state("");
  let refusal = $state<Sentence | null>(null);
  let saving = $state(false);
  let section: HTMLElement;
  /** Bumped by a clear: a page asked before it would list erased items again. */
  let erased = 0;

  // The core publishes `settings.changed`: once it did, the store holds the
  // newest state, newer than any answer to `settings.get`.
  const core = $derived(newest(loaded.kind === "ready" ? loaded.settings : null, hud.settings));
  const shown = $derived.by(() => {
    if (core === null) return null;
    return asked !== null && core.revision <= asked.revision ? { ...core, memory: asked.memory } : core;
  });
  /** Read once: the dates are named against the day the screen opened. */
  const nowMs = untrack(() => clock.now());

  /** An answer, or a refusal when the core could not be reached. */
  async function ask(command: Parameters<Send>[0]): Promise<CommandOutcome> {
    try {
      return await send(command);
    } catch {
      return { status: "rejected", error: { code: "unavailable", command: command.type } };
    }
  }

  /** Reads the settings again; one already shown stays until the answer. */
  async function loadSettings(): Promise<void> {
    if (loaded.kind !== "ready") loaded = { kind: "loading" };
    const outcome = await ask({ type: "settings.get" });
    if (outcome.status === "settings") loaded = { kind: "ready", settings: outcome.settings };
    else if (loaded.kind !== "ready") loaded = { kind: "failed" };
  }

  /** Reads the first page of the memory. */
  async function load(): Promise<void> {
    page = "loading";
    moreFailed = false;
    const outcome = await ask({ type: "memory.list", after: null, limit: MEMORY_PAGE_SIZE });
    if (outcome.status !== "memory") {
      page = "failed";
      items = [];
      total = 0;
      next = null;
      return;
    }
    items = outcome.items;
    total = outcome.total;
    next = outcome.next;
    page = "ready";
  }

  /** Adds the next page, when there is one and none is on its way. */
  async function more(): Promise<void> {
    const after = next;
    if (after === null || moreBusy) return;
    moreBusy = true;
    moreFailed = false;
    const asOf = erased;
    const outcome = await ask({ type: "memory.list", after, limit: MEMORY_PAGE_SIZE });
    moreBusy = false;
    if (asOf !== erased) return;
    if (outcome.status !== "memory") {
      moreFailed = true;
      return;
    }
    items = [...items, ...outcome.items];
    total = outcome.total;
    next = outcome.next;
  }

  async function setMemory(on: boolean): Promise<void> {
    const base = shown;
    if (base === null) return;
    announced = null;
    let outcome: CommandOutcome;
    try {
      outcome = await send({ type: "settings.update", settings: { ...base, memory: on } });
    } catch {
      asked = null;
      resets += 1;
      announced = () => texts.memory.refused.unreachable;
      return;
    }
    if (outcome.status === "accepted") {
      asked = { memory: on, revision: base.revision };
      // The revision went up: read it again, so the next change is sent at it
      // even without the core's event.
      void loadSettings();
      announced = on ? null : () => texts.memory.turnedOff;
      return;
    }
    // A conflict reads the core's newer settings; any other refusal leaves the
    // checkbox on what the core holds.
    if (outcome.status === "rejected" && outcome.error.code === "conflict") void loadSettings();
    asked = null;
    resets += 1;
    announced =
      outcome.status === "rejected" ? () => settingRefusal(outcome.error) : () => texts.memory.refused.other;
  }

  async function forget(id: MemoryId): Promise<void> {
    announced = null;
    const index = items.findIndex((item) => item.id === id);
    let outcome: CommandOutcome;
    try {
      outcome = await send({ type: "memory.forget", id });
    } catch {
      announced = () => texts.memory.refused.unreachable;
      return;
    }
    if (outcome.status !== "accepted") {
      announced =
        outcome.status === "rejected" ? () => memoryRefusal(outcome.error) : () => texts.memory.refused.other;
      // The core no longer has it: neither does the list.
      if (outcome.status === "rejected" && outcome.error.code === "unknown_memory_item") {
        await drop(id);
        await tick();
        focusAfterRemoval(section, "[data-edit]", index, "input[type=checkbox]");
      }
      return;
    }
    await drop(id);
    announced = () => texts.memory.forgotten;
    await tick();
    focusAfterRemoval(section, "[data-edit]", index, "input[type=checkbox]");
  }

  /** Focuses the control `selector` of the item `id` once it is drawn. */
  async function focusRow(selector: string, id: MemoryId): Promise<void> {
    await tick();
    section.querySelector<HTMLElement>(`[data-item="${CSS.escape(id)}"] ${selector}`)?.focus();
  }

  function edit(item: MemoryItem): void {
    if (saving) return;
    announced = null;
    editing = item.id;
    draft = item.content;
    refusal = null;
    void focusRow("input", item.id);
  }

  function cancelEdit(id: MemoryId): void {
    if (saving) return;
    editing = null;
    void focusRow("[data-edit]", id);
  }

  async function save(): Promise<void> {
    if (editing === null || saving) return;
    const id = editing;
    const content = draft;
    saving = true;
    announced = null;
    refusal = null;
    let outcome: CommandOutcome | null = null;
    try {
      outcome = await send({ type: "memory.update", id, content });
    } catch {
      // Said below: nothing changed.
    }
    saving = false;
    if (outcome?.status === "accepted") {
      items = items.map((item) => (item.id === id ? { ...item, content: content.trim() } : item));
      editing = null;
      announced = () => texts.memory.corrected;
      void focusRow("[data-edit]", id);
      return;
    }
    const error = outcome?.status === "rejected" ? outcome.error : null;
    // The core no longer has it: neither does the list.
    if (error?.code === "unknown_memory_item") {
      const index = items.findIndex((item) => item.id === id);
      editing = null;
      announced = () => memoryRefusal(error);
      await drop(id);
      await tick();
      focusAfterRemoval(section, "[data-edit]", index, "input[type=checkbox]");
      return;
    }
    if (editing !== id) return;
    if (outcome === null) refusal = () => texts.memory.refused.unreachable;
    else refusal = error === null ? () => texts.memory.refused.other : () => memoryRefusal(error);
  }

  /** Escape on the field or its buttons cancels the correction only. */
  function onEscape(event: KeyboardEvent, id: MemoryId): void {
    // A key that ends an input method's composition is not for us.
    if (event.key !== "Escape" || event.isComposing) return;
    // The window's Escape would close the settings.
    event.preventDefault();
    cancelEdit(id);
  }

  function onFieldKey(event: KeyboardEvent, id: MemoryId): void {
    if (event.key === "Enter" && !event.isComposing) {
      event.preventDefault();
      void save();
    } else onEscape(event, id);
  }

  async function drop(id: MemoryId): Promise<void> {
    if (!items.some((item) => item.id === id)) return;
    items = items.filter((item) => item.id !== id);
    total = Math.max(0, total - 1);
    // An emptied page with more after it shows the next one.
    if (items.length === 0 && next !== null) await more();
  }

  async function clearAll(): Promise<void> {
    if (clearing) return;
    clearing = true;
    announced = null;
    let outcome: CommandOutcome;
    try {
      outcome = await send({ type: "memory.clear" });
    } catch {
      clearing = false;
      announced = () => texts.memory.refused.unreachable;
      return;
    }
    clearing = false;
    if (outcome.status !== "accepted") {
      announced =
        outcome.status === "rejected" ? () => memoryRefusal(outcome.error) : () => texts.memory.refused.other;
      return;
    }
    confirming = false;
    editing = null;
    erased += 1;
    items = [];
    total = 0;
    next = null;
    announced = () => texts.memory.cleared;
  }

  void loadSettings();
  void load();
</script>

<section bind:this={section} aria-labelledby="memory-title" aria-busy={page === "loading" || (shown === null && loaded.kind !== "failed")}>
  <h2 id="memory-title" class="text-title">{texts.memory.title}</h2>

  {#if shown === null}
    {#if loaded.kind === "failed"}
      <p class="note problem" role="alert">{texts.memory.settingLoadFailed}</p>
      <Button size="compact" onclick={() => void loadSettings()}>{texts.memory.retry}</Button>
    {:else}
      <p class="note" role="status">{texts.memory.loading}</p>
    {/if}
  {:else}
    {#key resets}
      <div class="rows">
        <SettingRow label={texts.memory.remember}>
          {#snippet control(id)}
            <Checkbox {id} checked={shown.memory} onchange={(event) => void setMemory((event.currentTarget as HTMLInputElement).checked)} />
          {/snippet}
        </SettingRow>
      </div>
    {/key}
  {/if}

  {#if page === "loading"}
    <p class="note" role="status">{texts.memory.loading}</p>
  {:else if page === "failed"}
    <p class="note problem" role="alert">{texts.memory.loadFailed}</p>
    <Button size="compact" onclick={() => void load()}>{texts.memory.retry}</Button>
  {:else if items.length === 0 && next === null}
    <p class="note" role="status">{texts.memory.empty}</p>
  {:else}
    <ul class="items">
      {#each items as item (item.id)}
        {@const task = procedureTask(item)}
        <li class="item" data-item={item.id}>
          {#if editing === item.id}
            <div class="text">
              {#if task !== null}
                <span class="task">{task}</span>
              {/if}
              <TextField
                label={texts.memory.editField}
                bind:value={draft}
                error={refusal?.()}
                readonly={saving}
                onkeydown={(event) => onFieldKey(event, item.id)}
              />
              <span class="visually-hidden" role="alert">{refusal?.() ?? ""}</span>
            </div>
            <span class="actions">
              <Button size="compact" aria-disabled={saving} onclick={() => void save()} onkeydown={(event) => onEscape(event, item.id)}>
                {texts.memory.save}
              </Button>
              <Button size="compact" aria-disabled={saving} onclick={() => cancelEdit(item.id)} onkeydown={(event) => onEscape(event, item.id)}>
                {texts.memory.cancel}
              </Button>
            </span>
          {:else}
            <span class="text">
              {#if task !== null}
                <span class="task">{task}</span>
              {/if}
              <span class="content">{item.content}</span>
              <span class="date">{rememberedLabel(item.createdAtMs, nowMs)}</span>
            </span>
            <span class="actions">
              <Button size="compact" data-edit aria-label={texts.memory.editThis(itemLabel(item))} onclick={() => edit(item)}>
                {texts.memory.edit}
              </Button>
              <Button size="compact" aria-label={texts.memory.forgetThis(itemLabel(item))} onclick={() => void forget(item.id)}>
                {texts.memory.forget}
              </Button>
            </span>
          {/if}
        </li>
      {/each}
    </ul>
    {#if moreFailed}
      <p class="note problem" role="alert">{texts.memory.moreFailed}</p>
    {/if}
    {#if next !== null}
      <div class="more">
        <Button size="compact" aria-disabled={moreBusy} onclick={() => void more()}>
          {moreBusy ? texts.memory.loadingMore : texts.memory.more}
        </Button>
      </div>
    {/if}
    <div class="footer">
      <span class="count">{countLabel(items.length, total)}</span>
      <Button variant="warning" onclick={() => (confirming = true)}>{texts.memory.clearAll}</Button>
    </div>
  {/if}

  {#if confirming}
    <div class="confirm" role="alert">
      <p>{texts.memory.clearQuestion(total)}</p>
      <div class="actions">
        <Button variant="danger" aria-disabled={clearing} onclick={() => void clearAll()}>{texts.memory.clearConfirm}</Button>
        <Button aria-disabled={clearing} onclick={() => { if (!clearing) confirming = false; }}>{texts.memory.cancel}</Button>
      </div>
    </div>
  {/if}

  <div class="live" role="status">{announced?.() ?? ""}</div>
</section>

<style>
  h2 {
    margin: 0 0 var(--space-24);
  }

  .items {
    list-style: none;
    margin: var(--space-16) 0 0;
    padding: 0;
  }

  /* The mockup's memory row: the text and its date, then its buttons. */
  .item {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: var(--space-16);
    align-items: center;
    padding: var(--space-12) 0;
    border-top: var(--stroke-hairline) solid var(--color-line-faint);
  }

  .item:last-child {
    border-bottom: var(--stroke-hairline) solid var(--color-line-faint);
  }

  .task {
    display: block;
    margin-bottom: var(--space-4);
    font-size: var(--text-small);
    font-weight: var(--weight-medium);
    color: var(--color-accent);
    overflow-wrap: anywhere;
  }

  .content {
    display: block;
    font-size: var(--text-body);
    line-height: 1.4;
    overflow-wrap: anywhere;
  }

  .date {
    display: block;
    margin-top: 3px;
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  .more {
    margin-top: var(--space-12);
  }

  /* « 5 souvenirs affichés sur 38 », then the amber « Tout effacer ». */
  .footer {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: var(--space-16);
    margin-top: var(--space-16);
  }

  .count {
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  .confirm {
    margin-top: var(--space-16);
    padding: var(--space-12) var(--space-16);
    border: var(--stroke-hairline) solid var(--color-warning);
    border-radius: var(--radius);
    font-size: var(--text-small);
  }

  .confirm p {
    margin: 0 0 var(--space-12);
  }

  .actions {
    display: flex;
    gap: var(--space-8);
    flex-wrap: wrap;
  }

  .note {
    margin: var(--space-16) 0 0;
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }

  .problem {
    color: var(--color-danger);
  }
</style>
