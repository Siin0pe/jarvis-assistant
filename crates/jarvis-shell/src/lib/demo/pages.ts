// Demo pages that are not a replay of core events: `?demo=<name>` shows the
// page registered here under that name, before looking for a fixture.
// Dev only, like the rest of `src/lib/demo/`.

import type { Component } from "svelte";

import ApprovalDemo from "./ApprovalDemo.svelte";
import AutostartDemo from "./AutostartDemo.svelte";
import ComponentsPage from "./ComponentsPage.svelte";
import DiagnosticDemo from "./DiagnosticDemo.svelte";
import FullscreenDemo from "./FullscreenDemo.svelte";
import EdgesDemo from "./EdgesDemo.svelte";
import HistoryDemo from "./HistoryDemo.svelte";
import JourneyDemo from "./JourneyDemo.svelte";
import NavigationDemo from "./NavigationDemo.svelte";
import MailDemo from "./MailDemo.svelte";
import OfficeDemo from "./OfficeDemo.svelte";
import OnboardingDemo from "./OnboardingDemo.svelte";
import PopupsDemo from "./PopupsDemo.svelte";
import { popupSamples } from "./popups";
import OrbDemo from "./orb/OrbDemo.svelte";
import OrbStatesDemo from "./orb/OrbStatesDemo.svelte";
import ReducedDemo from "./ReducedDemo.svelte";
import SettingsDemo from "./SettingsDemo.svelte";
import SettingsListeningDemo from "./SettingsListeningDemo.svelte";
import SettingsMissingDemo from "./SettingsMissingDemo.svelte";
import SettingsVoiceDemo from "./SettingsVoiceDemo.svelte";
import SettingsWaylandDemo from "./SettingsWaylandDemo.svelte";
import SettingsPermissionsDemo from "./SettingsPermissionsDemo.svelte";
import SettingsPrivacyDemo from "./SettingsPrivacyDemo.svelte";
import SettingsRestartDemo from "./SettingsRestartDemo.svelte";
import SettingsRuleRemovalDemo from "./SettingsRuleRemovalDemo.svelte";
import SettingsThemeDemo from "./SettingsThemeDemo.svelte";
import SettingsUpdatesDemo from "./SettingsUpdatesDemo.svelte";
import { SETTINGS_SECTIONS } from "../nav/screen";
import FileChangeDemo from "./FileChangeDemo.svelte";
import ScreenLookDemo from "./ScreenLookDemo.svelte";
import TokensPage from "./TokensPage.svelte";

/** Demo pages, by `?demo=` name. */
export const demoPages: Partial<Record<string, Component>> = {
  // The commands' bridge: `status` and `profile.list` (JAR-138).
  diag: DiagnosticDemo,
  // Both windows and the moves between them (JAR-136).
  nav: NavigationDemo,
  // The reduced mode's orb, fed by `&stream=<fixture>` (JAR-146).
  orb: OrbDemo,
  // Its six states side by side, as the mockup's frame (JAR-146).
  orbs: OrbStatesDemo,
  // The settings: a model switch, and a section waiting for its core (JAR-150).
  settings: SettingsDemo,
  settings_missing: SettingsMissingDemo,
  // The voice column's settings changing (JAR-151).
  settings_voice: SettingsVoiceDemo,
  // The listening commands, their keys and the automatic pause (JAR-152).
  settings_listening: SettingsListeningDemo,
  settings_listening_wayland: SettingsWaylandDemo,
  // « Autorisations », a rule taken off, and « Confidentialité » (JAR-155).
  settings_permissions: SettingsPermissionsDemo,
  settings_rule_removal: SettingsRuleRemovalDemo,
  settings_privacy: SettingsPrivacyDemo,
  // « Fonctions » at « Relancer l'accueil » (JAR-269).
  settings_restart: SettingsRestartDemo,
  // The update found, downloaded and ready (JAR-159).
  settings_updates: SettingsUpdatesDemo,
  // The light theme turned on and off, on each section (JAR-154).
  settings_theme: SettingsThemeDemo,
  ...Object.fromEntries(SETTINGS_SECTIONS.map((section) => [`settings_theme_${section}`, SettingsThemeDemo])),
  // The design tokens, in both themes (JAR-132).
  tokens: TokensPage,
  // The full screen on a replayed fixture: `&fixture=<name>` (JAR-143).
  fullscreen: FullscreenDemo,
  // The full screen's header, chips and telemetry on replayed fixtures (JAR-145).
  edges: EdgesDemo,
  edges_bare: EdgesDemo,
  edges_starting: EdgesDemo,
  edges_down: EdgesDemo,
  edges_indicators: EdgesDemo,
  // The status bubble and the notices, by the orb and full screen (JAR-148).
  reduced_bubble: ReducedDemo,
  reduced_notices: ReducedDemo,
  notices_fullscreen: ReducedDemo,
  // The base components, in each state (JAR-135).
  components: ComponentsPage,
  // The popup frame, for each surface of the next tickets (JAR-160).
  ...Object.fromEntries(["web", ...Object.keys(popupSamples)].map((surface) => [`popup_${surface}`, PopupsDemo])),
  // The approval card (JAR-147): by the orb, with text from outside, a
  // deletion with the voice off, and in the full screen.
  card_orb: ApprovalDemo,
  card_orb_untrusted: ApprovalDemo,
  card_orb_delete: ApprovalDemo,
  card_fullscreen: ApprovalDemo,
  // The history, its empty and unreadable states (JAR-156).
  history: HistoryDemo,
  history_empty: HistoryDemo,
  history_unavailable: HistoryDemo,
  // « Regarder l'écran » and « Fichier modifié », with their content (JAR-162).
  popup_screen: ScreenLookDemo,
  popup_file: FileChangeDemo,
  // The e-mail template and the Office cards (JAR-163).
  popup_email: MailDemo,
  popup_office: OfficeDemo,
  // Resuming and deleting a conversation (JAR-157).
  history_resume: HistoryDemo,
  history_delete: HistoryDemo,
  // The first launch's model download, on the demo's install stream (JAR-158).
  onboarding: OnboardingDemo,
  // The first-launch journey's frame, a step at a time (JAR-263).
  journey: JourneyDemo,
  // The start with the computer: the first launch's question, and its switch
  // in « Fonctions » (JAR-189).
  autostart_question: AutostartDemo,
  autostart_setting: AutostartDemo,
};
