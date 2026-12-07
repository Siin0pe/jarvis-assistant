<script lang="ts">
  // The second half of `?demo=components`: the components put together as
  // each mockup uses them, one block per board, working with the keyboard.
  // Values belong to the demo, so the controls can be tried; none reaches the core.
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

  let model = $state("standard");
  let wake = $state(true);
  let speak = $state(true);
  let sensitivity = $state(60);
  let voice = $state("deep");
  let microphone = $state("system");
  let web = $state(true);
  let lightTheme = $state(false);
  let search = $state("");
  let chip = $state("web");

  const VOICES = [
    { value: "deep", label: "Française, grave" },
    { value: "clear", label: "Française, claire" },
    { value: "english", label: "Anglaise" },
  ];
  const MICROPHONES = [{ value: "system", label: "Micro du système" }];
  const CHIPS = [
    { id: "web", label: "Web" },
    { id: "screen", label: "Écran" },
    { id: "files", label: "Fichiers" },
    { id: "mail", label: "E-mails" },
    { id: "settings", label: "Réglages" },
  ];
</script>

<div class="boards">
  <section class="board settings" aria-labelledby="b-settings">
    <h3 id="b-settings" class="text-caption">Réglages · Modèle et voix</h3>
    <div class="two">
      <div>
        <h4 class="text-title">Modèle</h4>
        <fieldset>
          <legend class="hidden">Choix du modèle</legend>
          <RadioCard name="model" value="standard" bind:group={model} title="Standard" description="Qwen3.8-27B. Pour une carte graphique de 16 Go ou plus.">
            {#snippet aside()}<StatusBadge state="active" />{/snippet}
          </RadioCard>
          <RadioCard name="model" value="light" bind:group={model} title="Léger" description="Modèle plus petit, plus rapide, un peu moins précis." />
        </fieldset>
      </div>
      <div>
        <h4 class="text-title">Voix</h4>
        <div>
          <SettingRow label="Réveiller Jarvis en disant son nom">
            {#snippet control(id)}<Checkbox {id} bind:checked={wake} />{/snippet}
          </SettingRow>
          <SettingRow label="Répondre à voix haute">
            {#snippet control(id)}<Checkbox {id} bind:checked={speak} />{/snippet}
          </SettingRow>
          <SettingRow label="Sensibilité du réveil">
            {#snippet control(id)}<Slider {id} bind:value={sensitivity} />{/snippet}
          </SettingRow>
          <SettingRow label="Voix de Jarvis">
            {#snippet control(id)}<Select {id} options={VOICES} bind:value={voice} />{/snippet}
          </SettingRow>
          <SettingRow label="Micro">
            {#snippet control(id)}<Select {id} options={MICROPHONES} bind:value={microphone} />{/snippet}
          </SettingRow>
        </div>
        <div class="after"><Button>Tester la voix</Button></div>
      </div>
    </div>
  </section>

  <section class="board" aria-labelledby="b-features">
    <h3 id="b-features" class="text-caption">Réglages · Fonctions</h3>
    <div>
      <SettingRow label="Recherche web" help="Cherche sur le web et lit les pages utiles quand tu poses une question d'actualité.">
        {#snippet control(id, helpId)}<Switch {id} aria-describedby={helpId} bind:checked={web} />{/snippet}
      </SettingRow>
      <SettingRow label="Thème clair" help="Passe l'interface en tons clairs, pour les bureaux lumineux.">
        {#snippet control(id, helpId)}<Switch {id} aria-describedby={helpId} bind:checked={lightTheme} />{/snippet}
      </SettingRow>
    </div>
  </section>

  <section class="board" aria-labelledby="b-listen">
    <h3 id="b-listen" class="text-caption">Réglages · Écoute</h3>
    <p class="between"><span>« Jarvis »</span><span><Kbd>Ctrl</Kbd> <Kbd>Espace</Kbd></span></p>
    <p class="between"><span>« Jarvis, pause »</span><span><Kbd>Ctrl</Kbd> <Kbd>Maj</Kbd> <Kbd>P</Kbd></span></p>
    <p class="between"><span>« Jarvis, stop »</span><span><Kbd>Ctrl</Kbd> <Kbd>Maj</Kbd> <Kbd>S</Kbd></span></p>
  </section>

  <section class="board full" aria-labelledby="b-full">
    <h3 id="b-full" class="text-caption">Plein écran · panneaux et raccourcis</h3>
    <div class="panels">
      <Panel title="Recherche web">
        <p class="text-caption flush">3 pages lues pour cette réponse</p>
      </Panel>
      <Panel title="Documents Office" corners="two" ground="solid">
        <p class="text-caption flush">Deux crochets, fond plein</p>
      </Panel>
    </div>
    <nav aria-label="Fonctions" class="row">
      {#each CHIPS as item (item.id)}
        <Chip selected={chip === item.id} onclick={() => (chip = item.id)}>{item.label}</Chip>
      {/each}
    </nav>
  </section>

  <section class="board install" aria-labelledby="b-install">
    <h3 id="b-install" class="text-caption">Premier lancement</h3>
    <p class="between text-body"><span>8,1 Go sur 13,4 Go</span><span class="text-caption num">environ 3 minutes</span></p>
    <ProgressBar label="Téléchargement des modèles" value={0.6} valueText="8,1 Go sur 13,4 Go" />
    <ul class="items">
      <li><span>Modèle de langage</span><StatusBadge state="working" /></li>
      <li><span>Partie vision du modèle</span><StatusBadge state="waiting" /></li>
      <li><span>Voix française</span><StatusBadge state="ready" /></li>
    </ul>
    <ProgressBar label="Vérification" />
  </section>

  <section class="board" aria-labelledby="b-history">
    <h3 id="b-history" class="text-caption">Historique, e-mails et Office</h3>
    <TextField type="search" label="Chercher dans l'historique" placeholder="Chercher dans l'historique" bind:value={search} />
    <TextField label="Numéro de commande" showLabel placeholder="Par exemple 4821" value="48a" error="Un numéro de commande ne contient que des chiffres." />
    <div class="row">
      <Button variant="primary">Reprendre la conversation</Button>
      <Button>Exporter</Button>
      <Button variant="danger">Supprimer</Button>
    </div>
    <div class="row">
      <Button variant="primary">Accepter tout</Button>
      <Button>Voir dans Word</Button>
      <Button size="compact">Oublier</Button>
    </div>
  </section>
</div>

<style>
  .boards {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--space-24);
    align-items: start;
  }

  .board {
    display: flex;
    flex-direction: column;
    gap: var(--space-12);
    padding: var(--space-24) var(--space-28);
    background: var(--color-surface);
  }

  .settings {
    grid-column: 1 / -1;
  }

  .full {
    background: var(--color-bg);
  }

  h3 {
    margin: 0;
  }

  h4 {
    margin: 0 0 var(--space-20);
  }

  .two {
    display: grid;
    grid-template-columns: minmax(0, 1.15fr) minmax(0, 1fr);
    gap: var(--space-56);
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

  .after {
    margin-top: var(--space-20);
  }

  .panels {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--space-24);
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-8);
  }

  .flush {
    margin: 0;
  }

  .between,
  .items li {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin: 0;
  }

  .items {
    margin: var(--space-16) 0 0;
    padding: 0;
    list-style: none;
  }

  .items li {
    padding: 13px 0;
    border-top: var(--stroke-hairline) solid var(--color-line-faint);
  }

  .items li:last-child {
    border-bottom: var(--stroke-hairline) solid var(--color-line-faint);
  }
</style>
