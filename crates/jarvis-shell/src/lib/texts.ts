// Every text the HUD shows, in one module: French for now, as the mockups;
// English comes later by swapping this module (HUD rules, § 2).

/** The states a status badge names. */
export type BadgeState = "active" | "ready" | "waiting" | "working";

export const texts = {
  badge: {
    active: "Actif",
    ready: "Prêt",
    waiting: "En attente",
    working: "En cours",
  } satisfies Record<BadgeState, string>,
  progress: {
    /** Read by a screen reader when the progress has no known end. */
    indeterminate: "En cours",
  },
} as const;
