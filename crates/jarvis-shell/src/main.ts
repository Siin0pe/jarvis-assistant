import { mount } from "svelte";
import App from "./App.svelte";
import { withoutBrowserMenu } from "./lib/browser";
import "./lib/design/fonts";
import "./lib/design/tokens.css";
import "./lib/design/base.css";

// Every window of Jarvis loads this page (`tauri.conf.json`).
withoutBrowserMenu(window);

const target = document.getElementById("app");
if (!target) {
  throw new Error("#app element not found in index.html");
}

export default mount(App, { target });
