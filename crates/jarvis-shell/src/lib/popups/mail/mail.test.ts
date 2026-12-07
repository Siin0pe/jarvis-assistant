// @vitest-environment happy-dom
// The e-mail template surface (JAR-163): the templates, the text with its
// fields highlighted, one input per field that fills the text, and the
// actions, off when the plugin is not there to do them.
import { flushSync } from "svelte";
import { describe, expect, it, vi } from "vitest";
import { mailTemplates } from "../../demo/mailOffice";
import { find, render } from "../../ui/test/mount";
import MailTemplatePopup from "./MailTemplatePopup.svelte";

type Props = Parameters<typeof render<typeof MailTemplatePopup>>[1];

function popup(props: Partial<Props> = {}) {
  return render(MailTemplatePopup, {
    templates: mailTemplates,
    selectedId: "delay",
    values: {},
    onselect: () => {},
    onfill: () => {},
    ...props,
  });
}

/** Lets the copy's promise end, then draws. */
async function settled() {
  await new Promise((resolve) => setTimeout(resolve, 0));
  flushSync();
}

const holes = (root: HTMLElement) => [...root.querySelectorAll<HTMLElement>(".hole")];

describe("MailTemplatePopup", () => {
  it("highlights each field to complete where it goes in the subject and the body", () => {
    const root = popup();
    expect(holes(root).map((hole) => hole.textContent)).toEqual(["n° à compléter", "n° à compléter", "date à compléter"]);
    expect(holes(root).some((hole) => hole.classList.contains("filled"))).toBe(false);
    expect(find(root, "h3").textContent).toBe("Il manque deux informations");
  });

  it("puts a value typed on the right into the text", () => {
    const onfill = vi.fn();
    const root = popup({ onfill });
    const input = find<HTMLInputElement>(root, "input[placeholder='Par exemple 4821']");
    input.value = "4821";
    input.dispatchEvent(new Event("input", { bubbles: true }));
    expect(onfill).toHaveBeenCalledWith("order", "4821");

    const filledRoot = popup({ values: { order: "4821" } });
    const [subject, body] = holes(filledRoot);
    expect(subject?.textContent).toBe("4821");
    expect(subject?.classList.contains("filled")).toBe(true);
    expect(body?.textContent).toBe("4821");
    expect(find(filledRoot, "h3").textContent).toBe("Il manque une information");
  });

  it("labels each input with its field", () => {
    const root = popup();
    const input = find<HTMLInputElement>(root, "input[placeholder='Par exemple 12 décembre']");
    expect(find(root, `label[for='${CSS.escape(input.id)}']`).textContent).toBe("Nouvelle date");
  });

  it("marks the template shown, and asks its owner for another", () => {
    const onselect = vi.fn();
    const root = popup({ onselect });
    const buttons = [...root.querySelectorAll<HTMLButtonElement>("nav li button")];
    expect(buttons.map((b) => b.getAttribute("aria-current"))).toEqual(["true", null, null, null]);
    buttons[1]?.click();
    expect(onselect).toHaveBeenCalledWith("invoice");
  });

  it("keeps « Ouvrir dans la messagerie » and « Nouveau modèle » off, and says so, without the plugin", () => {
    const root = popup();
    const open = [...root.querySelectorAll("button")].find((b) => b.textContent?.trim() === "Ouvrir dans la messagerie");
    expect(open?.disabled).toBe(true);
    expect(root.textContent).toContain("L'ouverture dans la messagerie n'est pas encore reliée.");
    expect(find<HTMLButtonElement>(root, "nav > button").disabled).toBe(true);
  });

  it("hands the completed text to the plugin to open", () => {
    const onopen = vi.fn();
    const root = popup({ onopen, values: { order: "4821", date: "12 décembre" } });
    const open = [...root.querySelectorAll("button")].find((b) => b.textContent?.trim() === "Ouvrir dans la messagerie");
    expect(open?.disabled).toBe(false);
    open?.click();
    expect(onopen).toHaveBeenCalledWith(expect.stringContaining("Votre commande 4821 prend du retard."));
    expect(root.textContent).not.toContain("pas encore reliée");
  });

  it("copies the text and says so, or says it failed", async () => {
    const copy = vi.fn(async (_text: string) => {});
    const root = popup({ copy, values: { order: "4821" } });
    const button = [...root.querySelectorAll("button")].find((b) => b.textContent?.trim() === "Copier le texte");
    button?.click();
    await settled();
    expect(copy).toHaveBeenCalledWith(expect.stringContaining("Objet : Commande 4821 : nouvelle date de livraison"));
    expect(find(root, "[role='status']").textContent?.trim()).toBe("Texte copié.");

    const failing = popup({ copy: () => Promise.reject(new Error("denied")) });
    [...failing.querySelectorAll("button")].find((b) => b.textContent?.trim() === "Copier le texte")?.click();
    await settled();
    expect(find(failing, "[role='status']").textContent?.trim()).toBe("Le texte n'a pas pu être copié.");
  });
});
