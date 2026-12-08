<script lang="ts">
  // `?demo=onboarding[&t=<ms>]` (JAR-158): the first launch's screen on the
  // demo's install stream (`install.ts`). At `&t=` it shows that instant,
  // as a capture needs; left to run, it advances on the demo clock from
  // « Lecture des modèles… » to « Continuer ». Commands are answered as the
  // core would; `profile.select` comes from the protocol's recorded
  // outcome. Dev only.
  import { onMount } from "svelte";
  import type { Send } from "../bridge/send";
  import type { CommandOutcome } from "../protocol/CommandOutcome";
  import type { ModelInstall } from "../protocol/ModelInstall";
  import Onboarding from "../screens/Onboarding.svelte";
  import { installAt, ONBOARDING_END_MS } from "./install";
  import { demoSend } from "./outcomes";
  import { parseDemoParams } from "./params";
  import { ReplayClock } from "./replay";
  import { DemoTicker } from "./ticker";

  const params = parseDemoParams(location.search);
  const atMs = params?.atMs ?? null;
  const clock = new ReplayClock(0, atMs, params?.speed ?? 1);
  let install = $state<ModelInstall>(installAt(clock.now()));

  const accepted: CommandOutcome = { status: "accepted" };

  /** The installer's two commands are accepted; the rest as recorded. */
  const send: Send = (command) =>
    command.type === "models.download" || command.type === "models.pause"
      ? Promise.resolve(accepted)
      : demoSend(command);

  onMount(() => {
    if (atMs !== null) return;
    const ticker = new DemoTicker(
      clock,
      () => clock.now() < ONBOARDING_END_MS,
      (now) => (install = installAt(now)),
    );
    ticker.run();
    return () => ticker.stop();
  });
</script>

<Onboarding {install} {send} />
