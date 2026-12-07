<script lang="ts">
  // The table of `?demo=components`: each control in each of its states.
  // Hover and focus are forced by `pseudoStates.ts`; a state a control does
  // not have is a dash.
  import type { Snippet } from "svelte";
  import Button from "../ui/Button.svelte";
  import Checkbox from "../ui/Checkbox.svelte";
  import Chip from "../ui/Chip.svelte";
  import RadioCard from "../ui/RadioCard.svelte";
  import Select from "../ui/Select.svelte";
  import Slider from "../ui/Slider.svelte";
  import Switch from "../ui/Switch.svelte";
  import TextField from "../ui/TextField.svelte";

  type DemoState = "normal" | "hover" | "focus" | "disabled" | "error";

  const STATES: { state: DemoState; title: string }[] = [
    { state: "normal", title: "Normal" },
    { state: "hover", title: "Survol" },
    { state: "focus", title: "Focus" },
    { state: "disabled", title: "Désactivé" },
    { state: "error", title: "Erreur" },
  ];

  const INTERACTIVE: DemoState[] = ["normal", "hover", "focus", "disabled"];
  const WITH_ERROR: DemoState[] = [...INTERACTIVE, "error"];

  const VOICES = [
    { value: "deep", label: "Française, grave" },
    { value: "clear", label: "Française, claire" },
    { value: "english", label: "Anglaise" },
  ] as const;

  interface Row {
    name: string;
    states: DemoState[];
    cell: Snippet<[DemoState]>;
  }

  const rows: Row[] = [
    { name: "Bouton principal", states: INTERACTIVE, cell: primary },
    { name: "Bouton secondaire", states: INTERACTIVE, cell: secondary },
    { name: "Bouton danger", states: INTERACTIVE, cell: danger },
    { name: "Interrupteur", states: INTERACTIVE, cell: switchCell },
    { name: "Case à cocher", states: INTERACTIVE, cell: checkbox },
    { name: "Carte de choix", states: INTERACTIVE, cell: radioCard },
    { name: "Liste déroulante", states: WITH_ERROR, cell: select },
    { name: "Curseur", states: INTERACTIVE, cell: slider },
    { name: "Champ texte", states: WITH_ERROR, cell: textField },
    { name: "Puce", states: INTERACTIVE, cell: chip },
  ];
</script>

{#snippet primary(state: DemoState)}
  <Button variant="primary" disabled={state === "disabled"}>Accepter tout</Button>
{/snippet}

{#snippet secondary(state: DemoState)}
  <Button disabled={state === "disabled"}>Tester la voix</Button>
{/snippet}

{#snippet danger(state: DemoState)}
  <Button variant="danger" disabled={state === "disabled"}>Annuler</Button>
{/snippet}

{#snippet switchCell(state: DemoState)}
  <span class="pair">
    <Switch label="Recherche web" checked disabled={state === "disabled"} />
    <Switch label="Thème clair" disabled={state === "disabled"} />
  </span>
{/snippet}

{#snippet checkbox(state: DemoState)}
  <Checkbox checked disabled={state === "disabled"}>Répondre à voix haute</Checkbox>
{/snippet}

{#snippet radioCard(state: DemoState)}
  <RadioCard
    name="model-{state}"
    value="light"
    group={state === "normal" ? "light" : undefined}
    title="Léger"
    description="Plus petit, plus rapide."
    disabled={state === "disabled"}
  />
{/snippet}

{#snippet select(state: DemoState)}
  <Select
    label="Voix de Jarvis"
    options={VOICES}
    value="deep"
    disabled={state === "disabled"}
    invalid={state === "error"}
  />
{/snippet}

{#snippet slider(state: DemoState)}
  <Slider label="Sensibilité du réveil" value={60} disabled={state === "disabled"} />
{/snippet}

{#snippet textField(state: DemoState)}
  <TextField
    type="search"
    label="Chercher dans l'historique"
    placeholder="Chercher dans l'historique"
    disabled={state === "disabled"}
    value={state === "error" ? "build" : ""}
    error={state === "error" ? "La recherche n'a pas abouti." : undefined}
  />
{/snippet}

{#snippet chip(state: DemoState)}
  <span class="pair">
    <Chip selected disabled={state === "disabled"}>Web</Chip>
    <Chip disabled={state === "disabled"}>Écran</Chip>
  </span>
{/snippet}

<table>
  <thead>
    <tr>
      <th scope="col"><span class="text-caption">Composant</span></th>
      {#each STATES as { title } (title)}
        <th scope="col" class="text-label">{title}</th>
      {/each}
    </tr>
  </thead>
  <tbody>
    {#each rows as row (row.name)}
      <tr>
        <th scope="row" class="text-small">{row.name}</th>
        {#each STATES as { state } (state)}
          <td data-pseudo={state === "hover" || state === "focus" ? state : undefined}>
            {#if row.states.includes(state)}
              {@render row.cell(state)}
            {:else}
              <span class="text-caption" aria-label="sans objet">—</span>
            {/if}
          </td>
        {/each}
      </tr>
    {/each}
  </tbody>
</table>

<style>
  table {
    width: 100%;
    border-collapse: collapse;
    table-layout: fixed;
  }

  th,
  td {
    padding: var(--space-10) var(--space-12);
    border-top: var(--stroke-hairline) solid var(--color-line-faint);
    text-align: left;
    vertical-align: middle;
  }

  thead th {
    color: var(--color-accent);
    border-top: 0;
  }

  tbody th {
    width: 150px;
    font-weight: var(--weight-medium);
  }

  thead th:first-child {
    width: 150px;
  }

  .pair {
    display: inline-flex;
    gap: var(--space-10);
  }
</style>
