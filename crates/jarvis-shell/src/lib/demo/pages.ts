// Demo pages that are not a replay of core events: `?demo=<name>` shows the
// page registered here under that name, before looking for a fixture.
// Dev only, like the rest of `src/lib/demo/`.

import type { Component } from "svelte";

import ApprovalDemo from "./ApprovalDemo.svelte";
import AutostartDemo from "./AutostartDemo.svelte";
import ComponentsPage from "./ComponentsPage.svelte";
import DiagnosticDemo from "./DiagnosticDemo.svelte";
import FullscreenDemo from "./FullscreenDemo.svelte";
import FunctionWindowDemo from "./FunctionWindowDemo.svelte";
import EdgesDemo from "./EdgesDemo.svelte";
import HistoryDemo from "./HistoryDemo.svelte";
import JourneyDemo from "./JourneyDemo.svelte";
import NavigationDemo from "./NavigationDemo.svelte";
import OfficeDemo from "./OfficeDemo.svelte";
import OnboardingDemo from "./OnboardingDemo.svelte";
import PopupsDemo from "./PopupsDemo.svelte";
import { popupSamples } from "./popups";
import OrbDemo from "./orb/OrbDemo.svelte";
import OrbStatesDemo from "./orb/OrbStatesDemo.svelte";
import ReducedDemo from "./ReducedDemo.svelte";
import SettingsConnectionDemo from "./SettingsConnectionDemo.svelte";
import SettingsDemo from "./SettingsDemo.svelte";
import SettingsDisplayDemo from "./SettingsDisplayDemo.svelte";
import SettingsListeningDemo from "./SettingsListeningDemo.svelte";
import SettingsMissingDemo from "./SettingsMissingDemo.svelte";
import SettingsVoiceDemo from "./SettingsVoiceDemo.svelte";
import SettingsWaylandDemo from "./SettingsWaylandDemo.svelte";
import SettingsRulesDemo from "./SettingsRulesDemo.svelte";
import SettingsPrivacyDemo from "./SettingsPrivacyDemo.svelte";
import SettingsMemoryEditDemo from "./SettingsMemoryEditDemo.svelte";
import SettingsContextDemo from "./SettingsContextDemo.svelte";
import SettingsRestartDemo from "./SettingsRestartDemo.svelte";
import SettingsRuleRemovalDemo from "./SettingsRuleRemovalDemo.svelte";
import SettingsThemeDemo from "./SettingsThemeDemo.svelte";
import SettingsUpdatesDemo from "./SettingsUpdatesDemo.svelte";
import SettingsWaitingDemo from "./SettingsWaitingDemo.svelte";
import { SETTINGS_SECTIONS } from "../nav/screen";
import FileChangeDemo from "./FileChangeDemo.svelte";
import ScreenLookDemo from "./ScreenLookDemo.svelte";
import TokensPage from "./TokensPage.svelte";

/** The screens of the search for a service, in the window that adds a connection. */
const SEARCH_DEMOS = ["_searching", "_found", "_unofficial", "_servers", "_none", "_unreachable"];

/** Demo pages, by `?demo=` name. */
export const demoPages: Partial<Record<string, Component>> = {
  // The commands' bridge: `status` and `profile.list`.
  diag: DiagnosticDemo,
  // Both windows and the moves between them.
  nav: NavigationDemo,
  // The reduced mode's orb, fed by `&stream=<fixture>`.
  orb: OrbDemo,
  // Its six states side by side, as the mockup's frame.
  orbs: OrbStatesDemo,
  // The settings: a model switch, and a section waiting for its core.
  settings: SettingsDemo,
  settings_missing: SettingsMissingDemo,
  // The voice column's settings changing.
  settings_voice: SettingsVoiceDemo,
  // The listening commands, their keys and the automatic pause.
  settings_listening: SettingsListeningDemo,
  settings_listening_wayland: SettingsWaylandDemo,
  // The window that adds a connection, a screen at a time, in each theme.
  ...Object.fromEntries(
    ["", "_rights", "_address", "_waiting", "_ready", ...SEARCH_DEMOS].flatMap((screen) =>
      ["", "_light"].map((theme) => [`settings_connection${screen}${theme}`, SettingsConnectionDemo]),
    ),
  ),
  // A memory being corrected.
  settings_memory_edit: SettingsMemoryEditDemo,
  // « Fonctions » on the rules of « Fichiers », one taken off, and « Confidentialité ».
  settings_rules: SettingsRulesDemo,
  settings_rule_removal: SettingsRuleRemovalDemo,
  settings_privacy: SettingsPrivacyDemo,
  // « Affichage » in each mode, its screen unplugged, its screens unread.
  settings_display: SettingsDisplayDemo,
  settings_display_borderless: SettingsDisplayDemo,
  settings_display_windowed: SettingsDisplayDemo,
  settings_display_unplugged: SettingsDisplayDemo,
  settings_display_unread: SettingsDisplayDemo,
  // « Général » at « Relancer l'accueil ».
  settings_context: SettingsContextDemo,
  settings_restart: SettingsRestartDemo,
  // The update found, downloaded and ready.
  settings_updates: SettingsUpdatesDemo,
  // The settings with the waiting layer (approval card, notice and answer line).
  settings_waiting: SettingsWaitingDemo,
  // The light theme turned on and off, on each section.
  settings_theme: SettingsThemeDemo,
  ...Object.fromEntries(SETTINGS_SECTIONS.map((section) => [`settings_theme_${section}`, SettingsThemeDemo])),
  // The design tokens, in both themes.
  tokens: TokensPage,
  // The full screen on a replayed fixture: `&fixture=<name>`.
  fullscreen: FullscreenDemo,
  // The full screen's header, chips and telemetry on replayed fixtures.
  edges: EdgesDemo,
  edges_bare: EdgesDemo,
  edges_starting: EdgesDemo,
  edges_down: EdgesDemo,
  edges_indicators: EdgesDemo,
  // The notices and the reply, by the orb and full screen.
  reduced_notices: ReducedDemo,
  reduced_answer: ReducedDemo,
  notices_fullscreen: ReducedDemo,
  // The base components, in each state.
  components: ComponentsPage,
  // The popup frame, one page per surface.
  ...Object.fromEntries(["web", ...Object.keys(popupSamples)].map((surface) => [`popup_${surface}`, PopupsDemo])),
  // The approval card: by the orb, with text from outside, a
  // deletion with the voice off, and in the full screen.
  card_orb: ApprovalDemo,
  card_orb_untrusted: ApprovalDemo,
  card_orb_delete: ApprovalDemo,
  card_fullscreen: ApprovalDemo,
  // The history, its empty and unreadable states.
  history: HistoryDemo,
  history_empty: HistoryDemo,
  history_unavailable: HistoryDemo,
  // « Regarder l'écran » and « Fichier modifié », with their content.
  popup_screen: ScreenLookDemo,
  popup_file: FileChangeDemo,
  // The Office cards.
  popup_office: OfficeDemo,
  // Resuming and deleting a conversation.
  history_resume: HistoryDemo,
  history_delete: HistoryDemo,
  // The bar of functions on each side, and the reminders' window opened from it.
  function_window: FunctionWindowDemo,
  function_window_light: FunctionWindowDemo,
  function_window_top: FunctionWindowDemo,
  function_window_right: FunctionWindowDemo,
  // The mail templates' window opened from the bar.
  mail_templates_window: FunctionWindowDemo,
  mail_templates_window_light: FunctionWindowDemo,
  // The files' window opened from the bar.
  files_window: FunctionWindowDemo,
  files_window_light: FunctionWindowDemo,
  // The notes' window opened from the bar.
  notes_window: FunctionWindowDemo,
  notes_window_light: FunctionWindowDemo,
  // The revision cards' window, in each theme.
  function_window_study: FunctionWindowDemo,
  function_window_study_light: FunctionWindowDemo,
  // The first launch's model download, on the demo's install stream.
  onboarding: OnboardingDemo,
  // The first-launch journey's frame, a step at a time.
  journey: JourneyDemo,
  // The start with the computer: the first launch's question, and its switch
  // in « Général ».
  autostart_question: AutostartDemo,
  autostart_setting: AutostartDemo,
};
