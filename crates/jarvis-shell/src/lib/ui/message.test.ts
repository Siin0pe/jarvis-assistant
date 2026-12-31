// @vitest-environment happy-dom
// The one message: the tone it says, the role its caller gives it, its button
// and its framed form.
import { createRawSnippet } from "svelte";
import { describe, expect, it } from "vitest";
import Message from "./Message.svelte";
import { find, render } from "./test/mount";

const words = createRawSnippet(() => ({ render: () => "<span>La réponse a échoué.</span>" }));
const retry = createRawSnippet(() => ({ render: () => "<button>Réessayer</button>" }));

describe("Message", () => {
  it("is neutral and says nothing of how it is read out unless the caller does", () => {
    const message = find(render(Message, { children: words }), ".message");
    expect(message.tagName).toBe("P");
    expect(message.dataset.tone).toBe("neutral");
    expect(message.hasAttribute("role")).toBe(false);
  });

  it("keeps the caller's role, id and class, so a field can point to it", () => {
    const root = render(Message, { tone: "error", role: "alert", id: "name-error", class: "placed", children: words });
    const message = find(root, "#name-error");
    expect(message.getAttribute("role")).toBe("alert");
    expect(message.classList).toContain("placed");
    expect(message.dataset.tone).toBe("error");
    expect(message.textContent).toBe("La réponse a échoué.");
  });

  it("puts its button after its words, inside the one announced element", () => {
    const root = render(Message, { as: "div", role: "alert", action: retry, children: words });
    expect(find(root, '[role="alert"] button').textContent).toBe("Réessayer");
    expect(root.querySelectorAll('[role="alert"]')).toHaveLength(1);
  });

  it("frames the words as a title over the advice, announced together", () => {
    const root = render(Message, { boxed: true, tone: "wait", role: "alert", advice: "Vérifie le compte.", children: words });
    const box = find(root, '[role="alert"]');
    expect(box.tagName).toBe("DIV");
    expect(find(box, ".title").textContent).toBe("La réponse a échoué.");
    expect(box.textContent).toContain("Vérifie le compte.");
    expect(box.dataset.tone).toBe("wait");
  });
});
