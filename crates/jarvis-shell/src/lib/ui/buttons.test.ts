// @vitest-environment happy-dom
// The buttons, chips, panels, badges and progress bars: what they render and
// what a screen reader is told.
import { describe, expect, it, vi } from "vitest";
import Button from "./Button.svelte";
import Chip from "./Chip.svelte";
import Panel from "./Panel.svelte";
import ProgressBar from "./ProgressBar.svelte";
import StatusBadge from "./StatusBadge.svelte";
import Kbd from "./Kbd.svelte";
import { find, render, text } from "./test/mount";

describe("Button", () => {
  it("is a plain button that does not submit a form, unless asked", () => {
    const root = render(Button, { children: text("Exporter") });
    expect(find<HTMLButtonElement>(root, "button").type).toBe("button");
    const submit = render(Button, { type: "submit", children: text("Envoyer") });
    expect(find<HTMLButtonElement>(submit, "button").type).toBe("submit");
  });

  it("calls onclick, and never while disabled", () => {
    const onclick = vi.fn();
    find(render(Button, { onclick, children: text("Lancer") }), "button").click();
    expect(onclick).toHaveBeenCalledTimes(1);

    const blocked = vi.fn();
    find(render(Button, { onclick: blocked, disabled: true, children: text("Lancer") }), "button").click();
    expect(blocked).not.toHaveBeenCalled();
  });

  it("takes its look from its variant and passes accessible attributes on", () => {
    const root = render(Button, { variant: "danger", "aria-label": "Supprimer la conversation", children: text("×") });
    const button = find(root, "button");
    expect(button.classList).toContain("danger");
    expect(button.getAttribute("aria-label")).toBe("Supprimer la conversation");
  });
});

describe("Chip", () => {
  it("is a link marked as the current page when selected", () => {
    const link = find(render(Chip, { href: "#web", selected: true, children: text("Web") }), "a");
    expect(link.getAttribute("aria-current")).toBe("page");
    const other = find(render(Chip, { href: "#ecran", children: text("Écran") }), "a");
    expect(other.hasAttribute("aria-current")).toBe(false);
  });

  it("is a toggle button without a link, and a disabled button when disabled", () => {
    const onclick = vi.fn();
    const button = find(render(Chip, { selected: true, onclick, children: text("Web") }), "button");
    expect(button.getAttribute("aria-pressed")).toBe("true");
    button.click();
    expect(onclick).toHaveBeenCalledTimes(1);

    const disabled = render(Chip, { href: "#web", disabled: true, children: text("Web") });
    expect(disabled.querySelector("a")).toBeNull();
    expect(find<HTMLButtonElement>(disabled, "button").disabled).toBe(true);
  });
});

describe("Panel", () => {
  it("is a section named by its title, at the level it is given", () => {
    const root = render(Panel, { title: "Activité", level: 3, children: text("…") });
    const section = find(root, "section");
    const heading = find(root, "h3");
    expect(heading.textContent).toBe("Activité");
    expect(section.getAttribute("aria-labelledby")).toBe(heading.id);
  });

  it("draws the brackets it is asked for, hidden from screen readers", () => {
    const count = (corners: "none" | "two" | "four") =>
      render(Panel, { corners, children: text("…") }).querySelectorAll('.corner[aria-hidden="true"]').length;
    expect([count("none"), count("two"), count("four")]).toEqual([0, 2, 4]);
  });

  it("is not named when it has no title", () => {
    const section = find(render(Panel, { children: text("…") }), "section");
    expect(section.hasAttribute("aria-labelledby")).toBe(false);
  });
});

describe("ProgressBar", () => {
  it("tells its value as a percentage, and in words when given", () => {
    const bar = find(render(ProgressBar, { label: "Téléchargement", value: 0.6, valueText: "8,1 Go sur 13,4 Go" }), '[role="progressbar"]');
    expect(bar.getAttribute("aria-valuenow")).toBe("60");
    expect(bar.getAttribute("aria-valuetext")).toBe("8,1 Go sur 13,4 Go");
    expect(bar.getAttribute("aria-label")).toBe("Téléchargement");
  });

  it("keeps a share outside 0 to 1 at the nearest end", () => {
    const over = find(render(ProgressBar, { label: "a", value: 1.4 }), '[role="progressbar"]');
    const under = find(render(ProgressBar, { label: "b", value: -0.2 }), '[role="progressbar"]');
    expect([over.getAttribute("aria-valuenow"), under.getAttribute("aria-valuenow")]).toEqual(["100", "0"]);
    expect(find<HTMLElement>(over, ".fill").style.width).toBe("100%");
  });

  it("shows a share that is not a number as an unknown end, never a full bar", () => {
    const bar = find(render(ProgressBar, { label: "Téléchargement", value: Number.NaN }), '[role="progressbar"]');
    expect(bar.hasAttribute("aria-valuenow")).toBe(false);
    expect(find(bar, ".fill").classList).toContain("indeterminate");
  });

  it("has no value when the end is unknown, and says it is under way", () => {
    const bar = find(render(ProgressBar, { label: "Vérification" }), '[role="progressbar"]');
    expect(bar.hasAttribute("aria-valuenow")).toBe(false);
    expect(bar.getAttribute("aria-valuetext")).toBe("En cours");
  });
});

describe("StatusBadge", () => {
  it("names each state in French", () => {
    const words = (["active", "ready", "waiting", "working"] as const).map(
      (state) => find(render(StatusBadge, { state }), ".badge").textContent,
    );
    expect(words).toEqual(["Actif", "Prêt", "En attente", "En cours"]);
  });
});

describe("Kbd", () => {
  it("is a kbd element", () => {
    expect(find(render(Kbd, { children: text("Ctrl") }), "kbd").textContent).toBe("Ctrl");
  });
});
