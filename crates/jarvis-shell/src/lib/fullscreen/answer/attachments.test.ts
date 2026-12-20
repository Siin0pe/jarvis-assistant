// @vitest-environment happy-dom
import { tick } from "svelte";
import { describe, expect, it, vi } from "vitest";
import type { Send } from "../../bridge/send";
import { find, render } from "../../ui/test/mount";
import { saveImage } from "./clipboard";
import { ONE_GB, reference, withAttachments } from "./attachments";
import Composer from "./Composer.svelte";

const picker = vi.hoisted(() => ({ open: vi.fn(), stat: vi.fn(), save: vi.fn(), writeFile: vi.fn() }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: picker.open, save: picker.save }));
vi.mock("@tauri-apps/plugin-fs", () => ({ stat: picker.stat, writeFile: picker.writeFile }));

describe("local file references", () => {
  it("pastes into the collapsed composer without sending", async () => {
    const send = vi.fn<Send>(async () => ({ status: "accepted" }));
    const root = render(Composer, { turn: null, send, ready: true });
    const paste = new Event("paste", { bubbles: true, cancelable: true });
    Object.defineProperty(paste, "clipboardData", { value: { files: [], getData: () => "Bonjour" } });
    document.body.dispatchEvent(paste);
    await tick();
    expect(paste.defaultPrevented).toBe(true);
    expect(find<HTMLInputElement>(root, "input").value).toBe("Bonjour");
    expect(send).not.toHaveBeenCalled();
  });

  it("keeps pasted lines editable until Enter", async () => {
    const send = vi.fn<Send>(async () => ({ status: "turn_started", turnId: "t2" }));
    const root = render(Composer, { turn: null, send, ready: true });
    const paste = new Event("paste", { bubbles: true, cancelable: true });
    Object.defineProperty(paste, "clipboardData", { value: { files: [], getData: () => "A\r\n  B" } });
    document.body.dispatchEvent(paste);
    await tick();
    const area = find<HTMLTextAreaElement>(root, "textarea");
    expect(area.value).toBe("A\n  B");
    area.value += "C";
    area.dispatchEvent(new Event("input", { bubbles: true }));
    area.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    await vi.waitFor(() => expect(send).toHaveBeenCalledWith({type: "turn.submit", text: "A\n  BC"}));
  });

  it("only saves a pasted image after choosing a new local file", async () => {
    const png = new Blob(["image"], { type: "image/png" });
    picker.save.mockResolvedValueOnce(null).mockResolvedValueOnce("/tmp/paste.png");
    expect(await saveImage(png)).toBeNull();
    expect(picker.writeFile).not.toHaveBeenCalled();
    expect((await saveImage(png))?.reader).toBe("files.read");
    expect(picker.writeFile).toHaveBeenCalledWith("/tmp/paste.png", expect.any(Uint8Array), {createNew: true});
  });

  it("uses the available readers without inserting binary data", () => {
    expect(reference("C:/tmp/file.JPEG", 50).reader).toBe("files.read");
    expect(reference("/tmp/file.pdf", 50).reader).toBe("study.read_course");
    expect(reference("/tmp/file.docx", 50).reader).toBe("docx.read_file");
    expect(reference("/tmp/movie.mp4", 50).reader).toBeNull();
    expect(() => reference("/tmp/file.exe", 50)).toThrow();
    expect(withAttachments("hello", [])).toBe("hello");
  });

  it("accepts exactly 1 GB, asks again above it, preserves drafts and sends unique paths", async () => {
    const send = vi.fn<Send>(async () => ({ status: "turn_started", turnId: "t1" }));
    const root = render(Composer, { turn: null, send, ready: true });
    find<HTMLButtonElement>(root, "button.open").click();
    await tick();
    picker.open.mockResolvedValueOnce(["/tmp/a.txt", "/tmp/b.csv", "/tmp/a.txt"])
      .mockResolvedValueOnce(["/tmp/moved.csv"]);
    picker.stat.mockImplementation(async (path: string) => ({
      isFile: true, size: path.endsWith(".txt") ? ONE_GB : ONE_GB + 1,
    }));
    find<HTMLButtonElement>(root, "button.attach").click();
    await vi.waitFor(() => expect(root.textContent).toContain("dépasse 1 Go"));
    document.body.click();
    await tick();
    const input = find<HTMLInputElement>(root, "input");
    input.value = "Compare";
    input.dispatchEvent(new Event("input", { bubbles: true }));
    find<HTMLFormElement>(root, "form").requestSubmit();
    expect(send).not.toHaveBeenCalled();
    [...root.querySelectorAll("button")].find(b => b.textContent?.includes("Pointer vers"))?.click();
    await vi.waitFor(() => expect(root.textContent).toContain("moved.csv"));
    find<HTMLFormElement>(root, "form").requestSubmit();
    await vi.waitFor(() => expect(send).toHaveBeenCalledWith({
      type: "turn.submit",
      text: withAttachments("Compare", [reference("/tmp/a.txt", ONE_GB), reference("/tmp/moved.csv", ONE_GB + 1)]),
    }));
    await vi.waitFor(() => expect(root.querySelector("input")).toBeNull());
  });
});
