// @vitest-environment happy-dom
import { describe, expect, it } from "vitest";
import { withoutBrowserMenu } from "./browser";

describe("withoutBrowserMenu", () => {
  it("cancels the webview's context menu on any element, a field included", () => {
    const root = document.createElement("div");
    root.innerHTML = "<p>texte</p><input />";
    document.body.append(root);
    withoutBrowserMenu(root);
    for (const element of [root.querySelector("p"), root.querySelector("input")]) {
      const event = new MouseEvent("contextmenu", { bubbles: true, cancelable: true });
      element?.dispatchEvent(event);
      expect(event.defaultPrevented).toBe(true);
    }
    root.remove();
  });
});
