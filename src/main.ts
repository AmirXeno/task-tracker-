import { mount } from "svelte";
import App from "./App.svelte";
import "./style.css";
import Bell from "./Bell.svelte";
mount(location.search.includes("bell") ? Bell : App, {
  target: document.getElementById("root")!,
});
