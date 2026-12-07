import { describe, expect, it } from "vitest";
import { texts } from "../../texts";
import { filled, missingFields, plainText, type MailTemplate } from "./template";

const template: MailTemplate = {
  id: "delay",
  name: "Retard de livraison",
  to: "j.durand@exemple.fr",
  subject: [{ kind: "text", text: "Commande " }, { kind: "field", field: "order" }],
  body: [
    [{ kind: "text", text: "Bonjour," }],
    [
      { kind: "text", text: "Livraison le " },
      { kind: "field", field: "date" },
      { kind: "text", text: "." },
    ],
  ],
  fields: [
    { id: "order", label: "Numéro de commande", hole: "n° à compléter", example: "Par exemple 4821" },
    { id: "date", label: "Nouvelle date", hole: "date à compléter", example: "Par exemple 12 décembre" },
  ],
};
const labels = { to: "À", subject: "Objet" };

describe("mail template", () => {
  it("counts a blank value as empty", () => {
    expect(filled({ order: "  " }, "order")).toBeNull();
    expect(filled({ order: " 4821 " }, "order")).toBe("4821");
    expect(filled({}, "order")).toBeNull();
  });

  it("lists the fields still empty, in the template's order", () => {
    expect(missingFields(template, {}).map((f) => f.id)).toEqual(["order", "date"]);
    expect(missingFields(template, { date: "12 décembre" }).map((f) => f.id)).toEqual(["order"]);
    expect(missingFields(template, { order: "4821", date: "12 décembre" })).toEqual([]);
  });

  it("copies the values where the fields go, and a bracketed hole where one lacks", () => {
    expect(plainText(template, { order: "4821" }, labels)).toBe(
      "À : j.durand@exemple.fr\nObjet : Commande 4821\n\nBonjour,\n\nLivraison le [date à compléter].",
    );
  });

  it("says how many fields lack, in words", () => {
    const missing = texts.popups.mail.missing;
    expect(missing(0)).toBe("Tout est complété");
    expect(missing(1)).toBe("Il manque une information");
    expect(missing(2)).toBe("Il manque deux informations");
    expect(missing(12)).toBe("Il manque 12 informations");
  });
});
