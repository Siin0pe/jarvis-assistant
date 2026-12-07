// @vitest-environment happy-dom
import { describe, expect, it } from "vitest";
import { find, render } from "../ui/test/mount";
import StatusBubble from "./StatusBubble.svelte";

describe("StatusBubble", () => {
  it("keeps its live region while hidden, so the next text is read", () => {
    const root = render(StatusBubble, { bubble: null });
    expect(find(root, "[role=status]").textContent?.trim()).toBe("");
  });

  it("says what Jarvis does, an alert drawn as one", () => {
    const root = render(StatusBubble, { bubble: "modelDown" });
    const bubble = find(root, "[role=status] .bubble");
    expect(bubble.textContent).toBe("Le modèle est en panne");
    expect(bubble.classList).toContain("alert");
  });
});
