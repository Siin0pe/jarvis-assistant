import { mount } from "svelte";
import App from "./App.svelte";
import { withoutBrowserMenu } from "./lib/browser";
import { followUnit } from "./lib/design/scale";
import "./lib/design/fonts";
import "./lib/design/tokens.css";
import "./lib/design/base.css";
import { ORB_WINDOW, currentWindowLabel } from "./lib/windows/switch";

// Every window of Jarvis loads this page (`tauri.conf.json`).
withoutBrowserMenu(window);
// Before the mount: a component that hears a resize reads the new sizes. The
// orb's window is the size of what it shows, so its unit follows the screen.
followUnit(window, currentWindowLabel() === ORB_WINDOW ? () => window.screen : undefined);

const target = document.getElementById("app");
if (!target) {
  throw new Error("#app element not found in index.html");
}

export default mount(App, { target });
