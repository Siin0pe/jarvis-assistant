// « Fonctions » and « Général »: the installed plugins, each one's page
// (switch, access, tools and their permission, settings), then the theme,
// the start with the computer and the welcome opened again. Part of `texts`.

import { locale, msg } from "../language.svelte";
import type { PluginPermission } from "../protocol/PluginPermission";

/** A tool's permission, as the plugin page offers it. */
export type ToolLevel = "always" | "ask" | "never";
/** What a tool does, read from its manifest. */
export type ToolRisk = "read" | "change" | "delete";

/** « A », « A et B », « A, B et C », as the current language joins a list. */
function names(list: readonly string[]): string {
  return new Intl.ListFormat(locale(), { type: "conjunction" }).format(list);
}

export const pluginTexts = {
  /** A function's window, whose content the function builds. */
  functionWindow: {
    /** The frame of the page, read by a screen reader. */
    frame: (name: string) => msg("functions-functionWindow-frame", { name }),
    /** The handle that moves the window, with the mouse or the arrows. */
    move: (name: string) => msg("functions-functionWindow-move", { name }),
    close: (name: string) => msg("functions-functionWindow-close", { name }),
  },
  functions: {
    /** The full screen's chips' landmark. */
    get label() { return msg("functions-functions-label"); },
    /** Under the page's title. */
    get lead() { return msg("functions-functions-lead"); },
    count: (on: number, total: number) => msg("functions-functions-count", { count: on, total }),
    get loading() { return msg("functions-functions-loading"); },
    get loadFailed() { return msg("functions-functions-loadFailed"); },
    get retry() { return msg("functions-functions-retry"); },
    /** The core lists no plugin and cannot switch one. */
    get missing() { return msg("functions-functions-missing"); },
    get none() { return msg("functions-functions-none"); },
    tools: (n: number) => msg("functions-functions-tools", { count: n }),
    /** A function's state, after « N outils · » and « Version … · ». */
    get on() { return msg("functions-functions-on"); },
    get off() { return msg("functions-functions-off"); },
    get needsSettings() { return msg("functions-functions-needsSettings"); },
    get starting() { return msg("functions-functions-starting"); },
    get restarting() { return msg("functions-functions-restarting"); },
    get failed() { return msg("functions-functions-failed"); },
    version: (version: string) => msg("functions-functions-version", { version }),
    /** The switch, read by a screen reader. */
    enable: (name: string) => msg("functions-functions-enable", { name }),
    /** The plugins it needs that are off: its switch turns them on too. */
    alsoOn: (needed: readonly string[]) => msg("functions-functions-alsoOn", { names: names(needed) }),
    access: {
      get title() { return msg("functions-functions-access-title"); },
      get yes() { return msg("functions-functions-access-yes"); },
      get no() { return msg("functions-functions-access-no"); },
      rights: {
        get files() { return msg("functions-functions-access-rights-files"); },
        get network() { return msg("functions-functions-access-rights-network"); },
        get notify() { return msg("functions-functions-access-rights-notify"); },
        get clipboard() { return msg("functions-functions-access-rights-clipboard"); },
        get screen() { return msg("functions-functions-access-rights-screen"); },
        get system_commands() { return msg("functions-functions-access-rights-system_commands"); },
        get office() { return msg("functions-functions-access-rights-office"); },
        get mail() { return msg("functions-functions-access-rights-mail"); },
        get agenda() { return msg("functions-functions-access-rights-agenda"); },
        get conversation() { return msg("functions-functions-access-rights-conversation"); },
      } satisfies Record<PluginPermission, string>,
    },
    tabs: {
      get label() { return msg("functions-functions-tabs-label"); },
      get tools() { return msg("functions-functions-tabs-tools"); },
      get settings() { return msg("functions-functions-tabs-settings"); },
    },
    /** Under a tool's name: what it does to the user's data. */
    risks: {
      get read() { return msg("functions-functions-risks-read"); },
      get change() { return msg("functions-functions-risks-change"); },
      get delete() { return msg("functions-functions-risks-delete"); },
    } satisfies Record<ToolRisk, string>,
    levels: {
      get always() { return msg("functions-functions-levels-always"); },
      get ask() { return msg("functions-functions-levels-ask"); },
      get never() { return msg("functions-functions-levels-never"); }
    } satisfies Record<ToolLevel, string>,
    get allAsk() { return msg("functions-functions-allAsk"); },
    get noTools() { return msg("functions-functions-noTools"); },
    get saved() { return msg("functions-functions-saved"); },
    get permissionsFailed() { return msg("functions-functions-permissionsFailed"); },
    refused: {
      get unknown() { return msg("functions-functions-refused-unknown"); },
      get unavailable() { return msg("functions-functions-refused-unavailable"); },
      /** A plugin it needs is not installed. */
      get requirementMissing() { return msg("functions-functions-refused-requirementMissing"); },
      get requirementCycle() { return msg("functions-functions-refused-requirementCycle"); },
      get other() { return msg("functions-functions-refused-other"); },
      get unreachable() { return msg("shared-unreachable"); },
    },
    settings: {
      get loading() { return msg("functions-functions-settings-loading"); },
      get loadFailed() { return msg("functions-functions-settings-loadFailed"); },
      get save() { return msg("functions-functions-settings-save"); },
      get saving() { return msg("functions-functions-settings-saving"); },
      get saved() { return msg("functions-functions-settings-saved"); },
      /** A secret already kept: the field stays empty. */
      get secretSet() { return msg("functions-functions-settings-secretSet"); },
      required: (label: string) => msg("functions-functions-settings-required", { label }),
      notNumber: (label: string) => msg("functions-functions-settings-notNumber", { label }),
      refused: {
        get unavailable() { return msg("functions-functions-settings-refused-unavailable"); },
        get invalid() { return msg("functions-functions-settings-refused-invalid"); },
        get other() { return msg("functions-functions-settings-refused-other"); },
        get unreachable() { return msg("shared-unreachable"); },
      },
    },
  },
  general: {
    /** The journey opened again from the settings (ADR-0072 point 6). */
    restart: {
      get title() { return msg("functions-general-restart-title"); },
      get action() { return msg("functions-general-restart-action"); },
      get opening() { return msg("functions-general-restart-opening"); },
      get refused() { return msg("functions-general-restart-refused"); },
      get other() { return msg("functions-general-restart-other"); },
      get unreachable() { return msg("shared-unreachable"); },
    },
  },
} as const;
