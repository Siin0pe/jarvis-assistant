<script lang="ts">
  // The first step: one field for a service's name or a server's address,
  // over the services and programs Jarvis knows, the servers a search found, or
  // what came of what was typed. Arrows move the choice in a list, Enter applies it.
  import type { Snippet } from "svelte";
  import type { CatalogueEntry } from "../../protocol/CatalogueEntry";
  import type { ConnectionInfo } from "../../protocol/ConnectionInfo";
  import type { FoundServer } from "../../protocol/FoundServer";
  import { language } from "../../language.svelte";
  import { localized } from "../../localized";
  import { menuTarget } from "../../nav/menu";
  import { texts } from "../../texts";
  import TextField from "../../ui/TextField.svelte";
  import ChoiceList from "../ChoiceList.svelte";
  import { addedAt, looksLikeAddress, matching } from "../connections";
  import { addedProgram, matchingPrograms, type KnownProgram } from "./programs";

  let {
    value = $bindable(""),
    entries,
    connections,
    invalid = false,
    onedit,
    onpick,
    onprogram,
    onenter,
    servers = null,
    onserver,
    children,
  }: {
    value?: string;
    entries: readonly CatalogueEntry[];
    connections: readonly ConnectionInfo[];
    invalid?: boolean;
    /** The field changed: what came of the last text goes. */
    onedit: () => void;
    onpick: (entry: CatalogueEntry) => void;
    onprogram: (program: KnownProgram) => void;
    /** Enter with nothing in a list to choose. */
    onenter: (typed: string) => void;
    /** The servers to choose from, when a search found several. */
    servers?: readonly FoundServer[] | null;
    onserver: (server: FoundServer) => void;
    /** What came of what was typed, in place of the known services or under the servers. */
    children?: Snippet;
  } = $props();

  const id = $props.id();
  // Back to the first choice when the text or the list changes.
  let selected = $derived.by(() => {
    void value;
    void servers;
    return 0;
  });
  const shown = $derived(matching(entries, value));
  const programs = $derived(matchingPrograms(value));
  const dialog = texts.connections.dialog;
  const choices = $derived(
    servers !== null
      ? servers.map((server) => ({
          key: server.url,
          icon: null,
          letter: server.publisher.charAt(0),
          name: server.publisher,
          what: server.official ? server.url : `${dialog.unofficial} · ${server.url}`,
          warned: !server.official,
          ...choiceState(server.url),
        }))
      : children === undefined
        ? [
            ...shown.map((entry) => ({
              key: entry.id,
              icon: entry.icon,
              name: localized(entry.name, language()),
              what: localized(entry.summary, language()),
              ...choiceState(entry.url),
            })),
            ...programs.map((program) => ({
              key: program.id,
              icon: null,
              letter: program.name.charAt(0),
              name: program.name,
              what: dialog.programs[program.id],
              ...choiceMark(addedProgram(connections, program) !== null),
            })),
          ]
        : [],
  );
  const listed = $derived(choices.length > 0);
  const choice = $derived(Math.min(selected, choices.length - 1));

  /** Whether the server at `url` is already among the connections. */
  function choiceState(url: string): { done: boolean; go: string } {
    return choiceMark(addedAt(connections, url) !== null);
  }

  function choiceMark(done: boolean): { done: boolean; go: string } {
    return { done, go: done ? dialog.added : dialog.choose };
  }

  function pick(index: number): void {
    if (servers !== null) onserver(servers[index]);
    else if (index < shown.length) onpick(shown[index]);
    else onprogram(programs[index - shown.length]);
  }

  function onkeydown(event: KeyboardEvent): void {
    if (event.isComposing) return;
    if ((event.key === "ArrowDown" || event.key === "ArrowUp") && listed) {
      event.preventDefault();
      selected = menuTarget(event.key, choice, choices.length) ?? choice;
    } else if (event.key === "Enter") {
      event.preventDefault();
      if (listed) pick(choice);
      else if (children !== undefined || value.trim() !== "") onenter(value.trim());
    }
  }
</script>

<TextField
  label={texts.connections.dialog.field}
  showLabel
  {invalid}
  placeholder={texts.connections.dialog.placeholder}
  role="combobox"
  aria-expanded={listed}
  aria-controls="{id}-list"
  aria-activedescendant={listed ? `${id}-list-${choices[choice].key}` : undefined}
  autocomplete="off"
  spellcheck={false}
  bind:value
  oninput={onedit}
  {onkeydown}
/>
{#if listed}
  <ChoiceList
    id="{id}-list"
    title={servers !== null ? dialog.serversFound : value.trim() !== "" ? dialog.knownOne : dialog.knownMany}
    {choices}
    selected={choice}
    onpick={pick}
  />
  <p class="hint">{dialog.keys}</p>
{/if}
{#if children !== undefined}
  {@render children()}
{:else if !listed && value.trim() !== ""}
  <p class="hint">{looksLikeAddress(value) ? dialog.enterAddress : dialog.enterName(value.trim())}</p>
{/if}

<style>
  .hint {
    margin: 0;
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }
</style>
