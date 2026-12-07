<script lang="ts">
  // Demo page `?demo=components` (dev only): every base component in each of
  // its states, then put together as the mockups use them, working with the
  // keyboard (JAR-135). `&theme=light` shows the light theme.
  import { onMount } from "svelte";
  import Button from "../ui/Button.svelte";
  import Checkbox from "../ui/Checkbox.svelte";
  import Chip from "../ui/Chip.svelte";
  import Kbd from "../ui/Kbd.svelte";
  import Panel from "../ui/Panel.svelte";
  import ProgressBar from "../ui/ProgressBar.svelte";
  import RadioCard from "../ui/RadioCard.svelte";
  import Select from "../ui/Select.svelte";
  import SettingRow from "../ui/SettingRow.svelte";
  import Slider from "../ui/Slider.svelte";
  import StatusBadge from "../ui/StatusBadge.svelte";
  import Switch from "../ui/Switch.svelte";
  import TextField from "../ui/TextField.svelte";
  import { forcePseudoStates } from "./pseudoStates";
  import StatesTable from "./StatesTable.svelte";

  const theme = new URLSearchParams(location.search).get("theme") === "light" ? "light" : "dark";

  // Values of the demo itself, so the controls can be tried; none reaches the core.
  let model = $state("standard");
  let wake = $state(true);
  let speak = $state(true);
  let sensitivity = $state(60);
  let voice = $state("deep");
  let search = $state("");
  let chip = $state("web");

  const CHIPS = [
    { id: "web", label: "Web" },
    { id: "screen", label: "Écran" },
    { id: "files", label: "Fichiers" },
    { id: "mail", label: "E-mails" },
  ];

  let page: HTMLElement | undefined = $state();
  onMount(() => {
    if (page) forcePseudoStates(page);
  });
</script>

<div class="page" data-theme={theme} bind:this={page}>
  <header>
    <p class="text-brand">JARVIS</p>
    <h1 class="text-display">Composants de base</h1>
    <p class="text-caption">Chaque composant dans chacun de ses états, puis assemblés comme dans les maquettes.</p>
  </header>

  <h2 class="text-title">États</h2>
  <StatesTable />

  <h2 class="text-title">Assemblés</h2>
  <div class="compositions">
    <Panel title="Recherche web">
      <p class="text-caption flush">Panneau, quatre crochets, fond translucide</p>
    </Panel>
    <Panel title="Documents Office" corners="two" ground="solid">
      <p class="text-caption flush">Panneau, deux crochets, fond plein</p>
    </Panel>

    <section class="column" aria-labelledby="h-model">
      <h3 id="h-model" class="text-heading">Modèle</h3>
      <fieldset>
        <legend class="hidden">Choix du modèle</legend>
        <RadioCard name="model" value="standard" bind:group={model} title="Standard" description="Pour une carte graphique de 16 Go ou plus.">
          {#snippet aside()}<StatusBadge state="active" />{/snippet}
        </RadioCard>
        <RadioCard name="model" value="light" bind:group={model} title="Léger" description="Plus petit, plus rapide, un peu moins précis." />
      </fieldset>
    </section>

    <section class="column" aria-labelledby="h-voice">
      <h3 id="h-voice" class="text-heading">Voix</h3>
      <div>
        <SettingRow label="Réveiller Jarvis en disant son nom">
          {#snippet control(id, helpId)}<Switch {id} aria-describedby={helpId} bind:checked={wake} />{/snippet}
        </SettingRow>
        <SettingRow label="Sensibilité du réveil" help="Plus haut, Jarvis se réveille plus facilement.">
          {#snippet control(id, helpId)}<Slider {id} aria-describedby={helpId} bind:value={sensitivity} />{/snippet}
        </SettingRow>
        <SettingRow label="Voix de Jarvis">
          {#snippet control(id)}<Select {id} options={[
            { value: "deep", label: "Française, grave" },
            { value: "clear", label: "Française, claire" },
          ]} bind:value={voice} />{/snippet}
        </SettingRow>
      </div>
      <Checkbox bind:checked={speak}>Répondre à voix haute</Checkbox>
      <div class="buttons">
        <Button variant="primary">Reprendre la conversation</Button>
        <Button>Exporter</Button>
        <Button variant="danger">Supprimer</Button>
        <Button size="compact">Oublier</Button>
      </div>
    </section>

    <section class="column" aria-labelledby="h-listen">
      <h3 id="h-listen" class="text-heading">Raccourcis et progression</h3>
      <p class="shortcut"><span>« Jarvis, pause »</span><span><Kbd>Ctrl</Kbd> <Kbd>Maj</Kbd> <Kbd>P</Kbd></span></p>
      <p class="shortcut"><span>« Jarvis »</span><span><Kbd>Ctrl</Kbd> <Kbd>Espace</Kbd></span></p>
      <nav aria-label="Fonctions" class="chips">
        {#each CHIPS as item (item.id)}
          <Chip selected={chip === item.id} onclick={() => (chip = item.id)}>{item.label}</Chip>
        {/each}
      </nav>
      <TextField type="search" label="Chercher dans l'historique" placeholder="Chercher dans l'historique" bind:value={search} />
      <TextField label="Destinataire" showLabel value="léa@" error="Cette adresse n'est pas complète." />
      <div class="progress">
        <p class="between text-small"><span>8,1 Go sur 13,4 Go</span><span class="text-caption num">environ 3 minutes</span></p>
        <ProgressBar label="Téléchargement des modèles" value={0.6} valueText="8,1 Go sur 13,4 Go" />
        <ProgressBar label="Vérification" />
      </div>
      <p class="between"><span>Modèle de langage</span><StatusBadge state="working" /></p>
      <p class="between"><span>Partie vision</span><StatusBadge state="waiting" /></p>
      <p class="between"><span>Voix française</span><StatusBadge state="ready" /></p>
    </section>
  </div>
</div>

<style>
  .page {
    box-sizing: border-box;
    min-height: 100%;
    padding: var(--space-40) var(--space-56) var(--space-64);
    background: var(--color-bg);
    color: var(--color-text);
  }

  header p,
  h1 {
    margin: 0 0 var(--space-6);
  }

  h2 {
    margin: var(--space-40) 0 var(--space-16);
  }

  h3 {
    margin: 0 0 var(--space-16);
  }

  .flush {
    margin: 0;
  }

  .compositions {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: var(--space-32) var(--space-40);
    align-items: start;
  }

  .column {
    display: flex;
    flex-direction: column;
    gap: var(--space-12);
  }

  fieldset {
    display: flex;
    flex-direction: column;
    gap: var(--space-10);
    margin: 0;
    padding: 0;
    border: 0;
  }

  .hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }

  .buttons,
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-8);
  }

  .shortcut,
  .between {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin: 0;
  }

  .progress {
    display: flex;
    flex-direction: column;
    gap: var(--space-10);
  }
</style>
