// @vitest-environment happy-dom
// « Copier le texte » (JAR-163) says done only for the text still on screen:
// a value typed while the clipboard write is pending makes it say nothing.
// A `.svelte.test.ts` file, so the props are runes state the test changes.
import { flushSync, mount, unmount } from "svelte";
import { expect, it } from "vitest";
import { mailTemplates } from "../../demo/mailOffice";
import type { FieldValues } from "./template";
import MailTemplatePopup from "./MailTemplatePopup.svelte";

it("says nothing of a copy once the text changed during it", async () => {
  let finish = () => {};
  const props = $state({
    templates: mailTemplates,
    selectedId: "delay",
    values: {} as FieldValues,
    onselect: () => {},
    onfill: () => {},
    copy: () => new Promise<void>((resolve) => (finish = resolve)),
  });
  const target = document.createElement("div");
  document.body.append(target);
  const popup = mount(MailTemplatePopup, { target, props });
  flushSync();

  [...target.querySelectorAll("button")].find((b) => b.textContent?.trim() === "Copier le texte")?.click();
  props.values = { order: "4" };
  flushSync();
  finish();
  await new Promise((resolve) => setTimeout(resolve, 0));
  flushSync();
  expect(target.querySelector("[role='status']")?.textContent?.trim()).toBe("");
  void unmount(popup);
});
