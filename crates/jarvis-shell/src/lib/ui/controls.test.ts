// @vitest-environment happy-dom
// The form controls: their names, their values, and the events they send.
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import Checkbox from "./Checkbox.svelte";
import RadioCard from "./RadioCard.svelte";
import Select from "./Select.svelte";
import ProgressBar from "./ProgressBar.svelte";
import Switch from "./Switch.svelte";
import TextArea from "./TextArea.svelte";
import TextField from "./TextField.svelte";
import RowFixture from "./test/RowFixture.svelte";
import functionRow from "../settings/FunctionRow.svelte?raw";
import restartRow from "../settings/RestartJourneyRow.svelte?raw";
import shortcutRow from "../settings/ShortcutCard.svelte?raw";
import toolList from "../settings/ToolList.svelte?raw";
import row from "./Row.svelte?raw";
import { find, render, text } from "./test/mount";

describe("Switch", () => {
  it("is a named checkbox with the switch role that toggles on a click", () => {
    const onchange = vi.fn();
    const input = find<HTMLInputElement>(render(Switch, { label: "Recherche web", onchange }), "input");
    expect([input.type, input.getAttribute("role"), input.getAttribute("aria-label")]).toEqual(["checkbox", "switch", "Recherche web"]);
    expect(input.checked).toBe(false);
    input.click();
    flushSync();
    expect(input.checked).toBe(true);
    expect(onchange).toHaveBeenCalledTimes(1);
  });

  it("does not toggle while disabled", () => {
    const input = find<HTMLInputElement>(render(Switch, { label: "Thème clair", disabled: true }), "input");
    input.click();
    expect(input.checked).toBe(false);
  });

  it("marks a pending switch with aria-disabled and keeps it enabled", () => {
    const input = find<HTMLInputElement>(render(Switch, { label: "Thème clair", pending: true }), "input");
    expect(input.getAttribute("aria-disabled")).toBe("true");
    expect(input.disabled).toBe(false);
  });
});

describe("Checkbox", () => {
  it("is named by its text, and a click on the text toggles it", () => {
    const root = render(Checkbox, { checked: true, children: text("Répondre à voix haute") });
    const input = find<HTMLInputElement>(root, "input");
    expect(input.labels?.[0]?.textContent?.trim()).toBe("Répondre à voix haute");
    find(root, "label span").click();
    flushSync();
    expect(input.checked).toBe(false);
  });
});

describe("Checkbox without text", () => {
  it("is the bare box, named by its label", () => {
    const root = render(Checkbox, { label: "Vérifier automatiquement", checked: true });
    expect(root.querySelector("label")).toBeNull();
    const input = find<HTMLInputElement>(root, "input");
    expect([input.checked, input.getAttribute("aria-label")]).toEqual([true, "Vérifier automatiquement"]);
  });
});

describe("RadioCard", () => {
  it("reports when chosen, and is described by its help", () => {
    const onchange = vi.fn();
    const root = render(RadioCard, { name: "model", value: "light", title: "Léger", description: "Plus rapide.", onchange });
    const input = find<HTMLInputElement>(root, "input");
    expect(find(root, `#${input.getAttribute("aria-describedby")}`).textContent).toBe("Plus rapide.");
    input.click();
    flushSync();
    expect(onchange).toHaveBeenCalledTimes(1);
  });

  it("is checked when the group holds its value", () => {
    const chosen = find<HTMLInputElement>(render(RadioCard, { name: "m", value: "standard", group: "standard", title: "Standard" }), "input");
    const other = find<HTMLInputElement>(render(RadioCard, { name: "n", value: "light", group: "standard", title: "Léger" }), "input");
    expect([chosen.checked, other.checked]).toEqual([true, false]);
  });

  it("marks a pending card with aria-disabled and keeps it enabled", () => {
    const root = render(RadioCard, { name: "model", value: "light", title: "Léger", pending: true });
    const input = find<HTMLInputElement>(root, "input");
    expect(input.getAttribute("aria-disabled")).toBe("true");
    expect(input.disabled).toBe(false);
    expect(root.querySelector("label")?.classList.contains("disabled")).toBe(true);
  });
});

describe("Select", () => {
  const options = [
    { value: "deep", label: "Française, grave" },
    { value: "clear", label: "Française, claire" },
  ];

  it("shows its value and reports a change", () => {
    const onchange = vi.fn();
    const select = find<HTMLSelectElement>(render(Select, { label: "Voix", options, value: "clear", onchange }), "select");
    expect(select.value).toBe("clear");
    expect(select.getAttribute("aria-label")).toBe("Voix");
    select.value = "deep";
    select.dispatchEvent(new Event("change", { bubbles: true }));
    flushSync();
    expect(onchange).toHaveBeenCalledTimes(1);
    expect(select.value).toBe("deep");
  });

  it("says when it is invalid", () => {
    const select = find(render(Select, { label: "Voix", options, invalid: true }), "select");
    expect(select.getAttribute("aria-invalid")).toBe("true");
    const valid = find(render(Select, { label: "Voix", options }), "select");
    expect(valid.hasAttribute("aria-invalid")).toBe(false);
  });
});

describe("TextField", () => {
  it("is named by its label, even when the label is not shown", () => {
    const input = find<HTMLInputElement>(render(TextField, { type: "search", label: "Chercher dans l'historique" }), "input");
    expect(input.type).toBe("search");
    expect(input.labels?.[0]?.textContent).toBe("Chercher dans l'historique");
    expect(input.hasAttribute("aria-invalid")).toBe(false);
  });

  it("keeps the id and the description a setting row gives it, and adds its error", () => {
    const help = document.createElement("p");
    help.id = "row-help";
    document.body.append(help);
    const input = find<HTMLInputElement>(
      render(TextField, { label: "Destinataire", id: "row", "aria-describedby": "row-help", error: "Adresse incomplète." }),
      "input",
    );
    expect(input.id).toBe("row");
    expect(input.getAttribute("aria-describedby")).toBe("row-help row-error");
    expect(find(document, "#row-error").textContent).toBe("Adresse incomplète.");
  });

  it("ties its error message to the field", () => {
    const input = find<HTMLInputElement>(render(TextField, { label: "Destinataire", error: "Adresse incomplète." }), "input");
    expect(input.getAttribute("aria-invalid")).toBe("true");
    expect(find(document, `#${input.getAttribute("aria-describedby")}`).textContent).toBe("Adresse incomplète.");
  });
});

describe("Row", () => {
  it("names its control by its title, and describes it by its help, read after the title", () => {
    const root = render(RowFixture, { help: "Lit les réponses." });
    const input = find<HTMLInputElement>(root, "input");
    expect(input.labels?.[0]?.textContent).toBe("Répondre à voix haute");
    const help = find(root, `#${input.getAttribute("aria-describedby")}`);
    expect(help.textContent).toBe("Lit les réponses.");
    expect(input.labels?.[0]?.nextElementSibling).toBe(help);
  });

  it("describes nothing without help", () => {
    const input = find(render(RowFixture, {}), "input");
    expect(input.hasAttribute("aria-describedby")).toBe(false);
  });

  it("asks for a switch's move on a click on its title, and leaves the switch where it is", () => {
    const onchange = vi.fn();
    const root = render(RowFixture, { onchange });
    find<HTMLLabelElement>(root, "label").click();
    flushSync();
    expect(onchange).toHaveBeenCalledWith(true);
    expect(find<HTMLInputElement>(root, "input").checked).toBe(false);
  });

  it("makes no label of a button's title, which describes the button", () => {
    const root = render(RowFixture, { button: true });
    expect(root.querySelector("label")).toBeNull();
    const button = find(root, "button");
    expect(find(root, `#${button.getAttribute("aria-describedby")}`).textContent).toBe("Répondre à voix haute");
  });
});

// Layout, which happy-dom does not compute: the rules themselves are held.
describe("Row in a narrow window", () => {
  it("shrinks a list, and wraps keys, rather than cover or crush the title", () => {
    expect(row).toMatch(/\.end > :global\(select\) \{\s*max-width: 100%;/);
    expect(row).not.toContain("min-width: min-content");
    expect(shortcutRow).toMatch(/\.waiting \{\s*flex-wrap: wrap;/);
    expect(toolList).toMatch(/li\.tool > \.end\) \{\s*flex-shrink: 0;\s*max-width: none;/);
  });

  it("keeps a function's line clickable to its edges, and dim when it is off", () => {
    expect(functionRow).toMatch(/\.choose\) \{\s*min-height: var\(--target-min\);\s*padding: var\(--space-12\);/);
    expect(functionRow).toMatch(/\.off \.help:not\(\[data-tone="error"\]\)\) \{\s*color: var\(--color-text-muted\);/);
  });

  it("gives the restart demo the row it scrolls to", () => {
    expect(restartRow).toContain('<Row class="restart"');
  });
});

describe("TextArea", () => {
  it("is named by its label and keeps the attributes of its screen", () => {
    const root = render(TextArea, { label: "Arguments", rows: 3, "aria-describedby": "help" });
    const area = find<HTMLTextAreaElement>(root, "textarea");
    expect(area.labels?.[0]?.textContent).toBe("Arguments");
    expect([area.getAttribute("rows"), area.getAttribute("aria-describedby")]).toEqual(["3", "help"]);
  });
});

describe("TextField marked wrong by its screen", () => {
  it("keeps the `aria-invalid` it is given, as the main entry's", () => {
    const root = render(TextField, { label: "Message", "aria-invalid": true });
    expect(find(root, "input").getAttribute("aria-invalid")).toBe("true");
  });
});

describe("TextField without a label", () => {
  it("draws none, so the screen's own `<label for>` names it alone", () => {
    const root = render(TextField, { id: "port" });
    expect(root.querySelector("label")).toBeNull();
    expect(find<HTMLInputElement>(root, "input").id).toBe("port");
  });
});

describe("ProgressBar as a meter", () => {
  it("reads as a level, with no sweep", () => {
    const root = render(ProgressBar, { meter: true, value: 0.42, label: "Niveau du micro" });
    expect(find(root, '[role="meter"]').getAttribute("aria-valuenow")).toBe("42");
    expect(root.querySelector(".shine")).toBeNull();
  });
});
