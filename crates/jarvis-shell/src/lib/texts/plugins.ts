// « Fonctions » and « Général »: the installed plugins, each one's page
// (switch, access, tools and their permission, settings), then the theme,
// the start with the computer and the welcome opened again. Part of `texts`.

import type { PluginPermission } from "../protocol/PluginPermission";
import { UNREACHABLE } from "./shared";

/** A tool's permission, as the plugin page offers it. */
export type ToolLevel = "always" | "ask" | "never";
/** What a tool does, read from its manifest. */
export type ToolRisk = "read" | "change" | "delete";
/** Which functions the list shows. */
export type PluginFilter = "all" | "on" | "off";

export const pluginTexts = {
  /** A function's window, whose content the function builds. */
  functionWindow: {
    /** The side's landmark: the functions with a window. */
    side: "Fonctions",
    /** The frame of the page, read by a screen reader. */
    frame: (name: string) => `Fenêtre de ${name}`,
    /** The function is off or gone. */
    unavailable: "Cette fonction est coupée.",
  },
  functions: {
    /** The full screen's chips' landmark. */
    label: "Fonctions",
    count: (on: number, total: number) => `${on} activée${on > 1 ? "s" : ""} sur ${total}`,
    filterLabel: "Filtre",
    filters: { all: "Toutes", on: "Activées", off: "Désactivées" } satisfies Record<PluginFilter, string>,
    loading: "Lecture des fonctions…",
    loadFailed: "Jarvis n'a pas pu lire les fonctions.",
    retry: "Réessayer",
    /** The core lists no plugin and cannot switch one. */
    missing: "Les fonctions ne sont pas disponibles.",
    none: "Aucune fonction n'est installée.",
    /** The filter leaves none. */
    noneShown: "Aucune fonction.",
    tools: (n: number) => (n === 1 ? "1 outil" : `${n} outils`),
    on: "Activée",
    off: "Désactivée",
    starting: "Démarrage…",
    restarting: "Redémarrage…",
    failed: "Coupée après trois plantages.",
    version: (version: string) => `Version ${version}`,
    /** The switch, read by a screen reader. */
    enable: (name: string) => `Activer ${name}`,
    access: {
      title: "Accès",
      yes: "Oui",
      no: "Non",
      rights: {
        files: "Fichiers",
        network: "Réseau",
        notify: "Notifications",
        clipboard: "Presse-papiers",
        screen: "Capture d'écran",
        system_commands: "Commandes système",
        office: "Word, PowerPoint et Excel",
        mail: "Messagerie",
        agenda: "Agenda",
        conversation: "Conversation",
      } satisfies Record<PluginPermission, string>,
    },
    tabs: {
      label: "Sujet",
      tools: (n: number) => `Outils (${n})`,
      settings: "Réglages",
    },
    table: { tool: "Outil", permission: "Autorisation" },
    risks: { read: "Lecture", change: "Modifie", delete: "Supprime" } satisfies Record<ToolRisk, string>,
    levels: { always: "Toujours", ask: "Demander", never: "Jamais" } satisfies Record<ToolLevel, string>,
    allAsk: "Tout demander",
    noTools: "Aucun outil.",
    saved: "Enregistré.",
    permissionsFailed: "Jarvis n'a pas pu lire les autorisations.",
    refused: {
      unknown: "Cette fonction n'existe plus.",
      unavailable: "Cette fonction ne peut pas être coupée.",
      other: "Le changement n'a pas pu se faire. Réessaie dans un instant.",
      unreachable: UNREACHABLE,
    },
    settings: {
      loading: "Lecture des réglages…",
      loadFailed: "Jarvis n'a pas pu lire les réglages.",
      save: "Enregistrer",
      saving: "Enregistrement…",
      saved: "Enregistré.",
      /** A secret already kept: the field stays empty. */
      secretSet: "Enregistré",
      required: (label: string) => `${label} : obligatoire.`,
      notNumber: (label: string) => `${label} : écris un nombre.`,
      refused: {
        unavailable: "Cette fonction ne peut pas être réglée pour l'instant.",
        invalid: "Jarvis refuse ces valeurs.",
        other: "Le changement n'a pas pu se faire. Réessaie dans un instant.",
        unreachable: UNREACHABLE,
      },
    },
  },
  general: {
    /** The journey opened again from the settings (ADR-0072 point 6). */
    restart: {
      action: "Relancer l'accueil",
      opening: "Ouverture de l'accueil…",
      refused: "Jarvis n'a pas pu rouvrir l'accueil.",
      other: "Jarvis n'a pas pu rouvrir l'accueil. Réessaie dans un instant.",
      unreachable: UNREACHABLE,
    },
  },
} as const;
