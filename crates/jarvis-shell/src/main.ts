import { mount } from "svelte";
import App from "./App.svelte";
import "./lib/design/fonts";
import "./lib/design/tokens.css";
import "./lib/design/base.css";

const target = document.getElementById("app");
if (!target) {
  throw new Error("#app element not found in index.html");
}

export default mount(App, { target });
