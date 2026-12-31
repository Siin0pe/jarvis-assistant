<script lang="ts">
  // The table of `?demo=components`: each control in each of its states.
  // Hover and focus are forced by `pseudoStates.ts`; a state a control does
  // not have is a dash.
  import type { Snippet } from "svelte";
  import Button from "../ui/Button.svelte";
  import Checkbox from "../ui/Checkbox.svelte";
  import FoldedMessage from "../ui/FoldedMessage.svelte";
  import IconButton from "../ui/IconButton.svelte";
  import RadioCard from "../ui/RadioCard.svelte";
  import Select from "../ui/Select.svelte";
  import Switch from "../ui/Switch.svelte";
  import TextArea from "../ui/TextArea.svelte";
  import TextField from "../ui/TextField.svelte";
  import { VOICES } from "./voices";

  type DemoState = "normal" | "hover" | "focus" | "disabled" | "error";

  const STATES: { state: DemoState; title: string }[] = [
    { state: "normal", title: "Normal" },
    { state: "hover", title: "Survol" },
    { state: "focus", title: "Focus" },
    { state: "disabled", title: "Désactivé" },
    { state: "error", title: "Erreur" },
  ];

  interface Row {
    name: string;
    /** Every control has the first four states; only fields have an error. */
    hasError?: true;
    cell: Snippet<[DemoState]>;
  }

  const rows: Row[] = [
    { name: "Bouton principal", cell: primary },
    { name: "Bouton secondaire", cell: secondary },
    { name: "Bouton danger", cell: danger },
    { name: "Bouton à icône", cell: iconButton },
    { name: "Bouton à icône enfoncé", cell: pressedButton },
    { name: "Croix de fermeture", cell: closeCross },
    { name: "Message replié", cell: folded },
    { name: "Interrupteur", cell: switchCell },
    { name: "Case à cocher", cell: checkbox },
    { name: "Carte de choix", cell: radioCard },
    { name: "Liste déroulante", hasError: true, cell: select },
    { name: "Champ texte", hasError: true, cell: textField },
    { name: "Champ de plusieurs lignes", hasError: true, cell: textArea },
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

{#snippet iconButton(state: DemoState)}
  <IconButton label="Historique" icon="history" tip="right" aria-disabled={state === "disabled"} />
{/snippet}

{#snippet pressedButton(state: DemoState)}
  <IconButton label="Couper le micro" tipText="Rétablir le micro" icon="micoff" tip="right" pressed warning aria-disabled={state === "disabled"} />
{/snippet}

{#snippet closeCross(state: DemoState)}
  <IconButton label="Fermer" icon="close" size="small" aria-disabled={state === "disabled"} />
{/snippet}

{#snippet folded(state: DemoState)}
  {#if state === "disabled"}
    <span class="text-caption" aria-label="sans objet">—</span>
  {:else}
    <FoldedMessage message="Le disque est presque plein." hint="Afficher le message" onclick={() => {}} />
  {/if}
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

{#snippet textArea(state: DemoState)}
  <TextArea label="Arguments, un par ligne" disabled={state === "disabled"} aria-invalid={state === "error" || undefined} />
{/snippet}

<table>
  <thead>
    <tr>
      <th scope="col"><span class="text-caption">Composant</span></th>
      {#each STATES as { title } (title)}
        <th scope="col" class="text-caption weight-medium">{title}</th>
      {/each}
    </tr>
  </thead>
  <tbody>
    {#each rows as row (row.name)}
      <tr>
        <th scope="row" class="text-caption">{row.name}</th>
        {#each STATES as { state } (state)}
          <td data-pseudo={state === "hover" || state === "focus" ? state : undefined}>
            {#if state !== "error" || row.hasError}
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
    padding: var(--space-8) var(--space-12);
    border-top: var(--stroke-hairline) solid var(--color-line-faint);
    text-align: left;
    vertical-align: middle;
  }

  thead th {
    color: var(--color-accent);
    border-top: 0;
  }

  tbody th {
    font-weight: var(--weight-medium);
  }

  thead th:first-child {
    width: 150px;
  }

  .pair {
    display: inline-flex;
    gap: var(--space-8);
  }
</style>
