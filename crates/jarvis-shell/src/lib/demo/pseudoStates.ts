// Demo only (`?demo=components`): shows a hover or a focus without a pointer
// or a keyboard, so one still capture holds every state of a component.
//
// Each style rule that uses `:hover` or `:focus-visible` is copied with that
// pseudo-class turned into a class (`.pseudo-hover`, `.pseudo-focus-visible`),
// and the demo puts the class on the elements of a cell marked
// `data-pseudo="hover"` or `data-pseudo="focus"`. The components keep their
// own CSS; nothing of this reaches the application.

/** The state a demo cell forces on its elements. */
export type ForcedState = "hover" | "focus";

const PSEUDO: Record<ForcedState, { pattern: RegExp; className: string }> = {
  hover: { pattern: /:hover\b/g, className: "pseudo-hover" },
  focus: { pattern: /:focus-visible\b/g, className: "pseudo-focus-visible" },
};

/** What can take the keyboard focus, so only it gets the focus class. */
const FOCUSABLE = "a[href], button, input, select, textarea, [tabindex]";

/** The copy of a rule with the forced pseudo-classes, or none if it has none. */
export function forcedRule(rule: CSSRule): string | undefined {
  if (rule instanceof CSSStyleRule) {
    let selector = rule.selectorText;
    for (const { pattern, className } of Object.values(PSEUDO)) {
      selector = selector.replace(pattern, `.${className}`);
    }
    return selector === rule.selectorText ? undefined : `${selector} { ${rule.style.cssText} }`;
  }
  if (rule instanceof CSSMediaRule) {
    const inner = forcedRules(rule.cssRules);
    return inner.length > 0 ? `@media ${rule.conditionText} { ${inner.join("\n")} }` : undefined;
  }
  return undefined;
}

function forcedRules(rules: CSSRuleList): string[] {
  return Array.from(rules).flatMap((rule) => forcedRule(rule) ?? []);
}

/** Copies the page's hover and focus rules once, then marks the cells under `root`. */
export function forcePseudoStates(root: HTMLElement): void {
  const copies = Array.from(document.styleSheets).flatMap((sheet) => {
    try {
      return forcedRules(sheet.cssRules);
    } catch {
      // A sheet of another origin cannot be read; the HUD's are all its own.
      return [];
    }
  });
  const style = document.createElement("style");
  style.dataset.demo = "pseudo-states";
  style.textContent = copies.join("\n");
  document.head.append(style);

  for (const cell of root.querySelectorAll<HTMLElement>("[data-pseudo]")) {
    const state = cell.dataset.pseudo;
    if (state !== "hover" && state !== "focus") {
      continue;
    }
    const targets = state === "focus" ? cell.querySelectorAll(FOCUSABLE) : cell.querySelectorAll("*");
    for (const element of targets) {
      element.classList.add(PSEUDO[state].className);
    }
  }
}
