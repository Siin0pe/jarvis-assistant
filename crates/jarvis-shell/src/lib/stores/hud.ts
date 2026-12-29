// What the HUD shows, as one state: the types and the empty state
// (`state.ts`, a leaf) and the events applied to it (`apply.ts`), re-exported
// here so every reader keeps one store module to import. It only records what
// the core said, it decides nothing (ADR-0005).

export * from "./state";
export * from "./exchanges";
export * from "./apply";
