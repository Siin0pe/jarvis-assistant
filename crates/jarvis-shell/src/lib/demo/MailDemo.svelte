<script lang="ts">
  // `?demo=popup_email[&t=<ms>]`: the e-mail template popup (JAR-163) at the
  // center. Stopped at `&t=`, it opens at 0.3 s and the demo types both
  // fields (`MAIL_TIMELINE`), so the bench draws a field filling the text;
  // running, the user types, picks another template and closes it, and the
  // buttons say what the plugin will do. Dev only.
  import { onDestroy } from "svelte";
  import { prefersReducedMotion } from "svelte/motion";
  import MailTemplatePopup from "../popups/mail/MailTemplatePopup.svelte";
  import PopupFrame from "../popups/PopupFrame.svelte";
  import { frameMotion, type PopupTimes } from "../popups/motion";
  import type { FieldValues } from "../popups/mail/template";
  import { texts } from "../texts";
  import Button from "../ui/Button.svelte";
  import { MAIL_TIMELINE, mailTemplates, typedAt } from "./mailOffice";
  import { parseDemoParams } from "./params";
  import { ReplayClock } from "./replay";
  import { DemoTicker } from "./ticker.svelte";

  const params = parseDemoParams(location.search);
  const frozen = params?.atMs != null;
  const clock = new ReplayClock(0, params?.atMs ?? null, params?.speed ?? 1);

  const OPEN_AT_MS = MAIL_TIMELINE.openAtMs;
  let times: PopupTimes = $state({ openedAtMs: OPEN_AT_MS, closedAtMs: null });
  const ticker = new DemoTicker(clock, frozen, (now) => frameMotion(times, now, prefersReducedMotion.current).moving);
  const motion = $derived(frameMotion(times, ticker.now, prefersReducedMotion.current));

  let selectedId = $state(mailTemplates[0]?.id ?? "");
  let typed: Record<string, FieldValues> = $state({});
  const values = $derived(frozen && selectedId === mailTemplates[0]?.id ? typedAt(ticker.now) : (typed[selectedId] ?? {}));
  let said: string | null = $state(null);

  function close() {
    if (times.closedAtMs !== null) return;
    const at = clock.now();
    times = { ...times, closedAtMs: at };
    ticker.run(at);
  }

  function reopen() {
    const at = clock.now();
    times = { openedAtMs: at, closedAtMs: null };
    ticker.run(at);
  }

  ticker.run(OPEN_AT_MS);
  onDestroy(() => ticker.stop());
</script>

<div class="desktop">
  {#if motion.present}
    <PopupFrame placement="center" title={texts.popups.mail.title} {motion} onclose={close}>
      <MailTemplatePopup
        templates={mailTemplates}
        {selectedId}
        {values}
        onselect={(id) => (selectedId = id)}
        onfill={(field, value) => (typed = { ...typed, [selectedId]: { ...typed[selectedId], [field]: value } })}
        oncreate={() => (said = "Démo : « Nouveau modèle » viendra avec jarvis.mail (JAR-30).")}
        onopen={() => (said = "Démo : jarvis.mail ouvrira ce message dans la messagerie (JAR-30).")}
      />
    </PopupFrame>
  {:else if !frozen && times.closedAtMs !== null}
    <div class="corner"><Button onclick={reopen}>Rouvrir</Button></div>
  {/if}
  {#if said}
    <p class="corner said" role="status">{said}</p>
  {/if}
</div>

<style>
  .desktop {
    position: fixed;
    inset: 0;
    background: var(--color-bg);
  }

  .corner {
    position: absolute;
    top: var(--space-24);
    left: var(--space-24);
  }

  .said {
    margin: 0;
    font-size: var(--text-small);
    color: var(--color-text-muted);
  }
</style>
