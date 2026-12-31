// @vitest-environment happy-dom
// A plugin's icon is an untrusted file: the HUD shows it as an image, never
// as part of its page, and a neutral icon when there is none to show.

import { flushSync } from "svelte";
import { describe, expect, it } from "vitest";

import { find, render } from "./test/mount";
import FunctionIcon from "./FunctionIcon.svelte";
import { ICONS } from "./icons";

const HOSTILE =
  '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" onload="window.hit = 1">' +
  '<script>window.hit = 1</script><a href="https://example.com"><path d="M0 0h24v24z"/></a></svg>';

describe("FunctionIcon", () => {
  it("shows the file as an image and puts none of it in the page", () => {
    const root = render(FunctionIcon, { svg: HOSTILE });

    expect(find(root, "img").getAttribute("src")).toBe(`data:image/svg+xml,${encodeURIComponent(HOSTILE)}`);
    expect(root.querySelector("svg, script, a, path, [onload]")).toBeNull();
    // The shape the user sees: the same URL, as the mask of the theme's colour.
    expect(find(root, ".drawing").style.getPropertyValue("--drawing")).toBe(`url("data:image/svg+xml,${encodeURIComponent(HOSTILE)}")`);
  });

  it("shows the neutral icon for a plugin with no file", () => {
    const root = render(FunctionIcon, { svg: null });

    expect(find(root, "path").getAttribute("d")).toBe(ICONS.plugin);
    expect(root.querySelector("img")).toBeNull();
  });

  it("shows the neutral icon for a file that does not load", () => {
    const root = render(FunctionIcon, { svg: "not a drawing" });

    find(root, "img").dispatchEvent(new Event("error"));
    flushSync();

    expect(find(root, "path").getAttribute("d")).toBe(ICONS.plugin);
    expect(root.querySelector("img")).toBeNull();
  });
});
