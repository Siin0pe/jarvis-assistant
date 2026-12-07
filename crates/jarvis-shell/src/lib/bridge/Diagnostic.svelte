<script lang="ts">
  // Diagnostic page of the commands' bridge (JAR-138): sends `status` and
  // `profile.list` when it opens, and again on demand, and shows each
  // answer as the core gave it, a refusal included. It takes its `send`, so
  // the demo gives it answers written by Rust and the app the core's.
  import type { Command } from "../protocol/Command";
  import type { CommandOutcome } from "../protocol/CommandOutcome";
  import type { Send } from "./send";

  let { send }: { send: Send } = $props();

  type Answer =
    | { kind: "waiting" }
    | { kind: "outcome"; outcome: CommandOutcome }
    | { kind: "failed"; message: string };

  const commands: { command: Command; label: string }[] = [
    { command: { type: "status" }, label: "Lire l'état du cœur" },
    { command: { type: "profile.list" }, label: "Lister les profils de modèle" },
  ];

  let answers: Record<string, Answer> = $state({});
  // The last run of each command: an older answer that comes back later
  // never replaces a newer one.
  const latest: Record<string, object> = {};

  async function run(command: Command): Promise<void> {
    const id = {};
    latest[command.type] = id;
    answers[command.type] = { kind: "waiting" };
    let answer: Answer;
    try {
      answer = { kind: "outcome", outcome: await send(command) };
    } catch (e: unknown) {
      answer = { kind: "failed", message: e instanceof Error ? e.message : String(e) };
    }
    if (latest[command.type] === id) answers[command.type] = answer;
  }

  $effect(() => {
    for (const { command } of commands) void run(command);
  });
</script>

<main aria-labelledby="diag-title">
  <h1 id="diag-title">Diagnostic du pont</h1>
  <p>Chaque commande passe par <code>send</code>, la seule entrée du HUD vers le cœur.</p>
  {#each commands as { command, label } (command.type)}
    {@const answer = answers[command.type]}
    <section aria-labelledby="title-{command.type}">
      <header>
        <h2 id="title-{command.type}"><code>{command.type}</code></h2>
        <button type="button" onclick={() => run(command)}>{label}</button>
      </header>
      <div aria-live="polite" aria-busy={answer === undefined || answer.kind === "waiting"}>
        {#if answer === undefined || answer.kind === "waiting"}
          <p>En attente de la réponse…</p>
        {:else if answer.kind === "failed"}
          <p class="refused">La commande n'a pas atteint le cœur : {answer.message}</p>
        {:else}
          {#if answer.outcome.status === "rejected"}
            <p class="refused">Refusée : {answer.outcome.error.code}</p>
          {/if}
          <pre>{JSON.stringify(answer.outcome, null, 2)}</pre>
        {/if}
      </div>
    </section>
  {/each}
</main>

<style>
  main {
    box-sizing: border-box;
    height: 100%;
    overflow: auto;
    padding: 1.5rem;
    /* Light on dark, well past 4.5:1, whatever the theme under it. */
    background: #0b1418;
    color: #d8eef6;
    font-family: system-ui, sans-serif;
  }
  h1 {
    margin: 0 0 0.5rem;
    font-size: 1.25rem;
  }
  section {
    margin-top: 1.25rem;
    border: 1px solid #2c4a56;
    border-radius: 6px;
    padding: 0.75rem 1rem;
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
  }
  h2 {
    margin: 0;
    font-size: 1rem;
  }
  button {
    font: inherit;
    color: #0b1418;
    background: #7fd8f0;
    border: 0;
    border-radius: 4px;
    padding: 0.35rem 0.75rem;
    cursor: pointer;
  }
  button:focus-visible {
    outline: 2px solid #ffffff;
    outline-offset: 2px;
  }
  pre {
    margin: 0.75rem 0 0;
    font-size: 0.75rem;
    white-space: pre-wrap;
  }
  .refused {
    color: #ffb4a8;
  }
</style>
