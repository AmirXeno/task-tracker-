import { mount } from "svelte";
import Unfinished from "../src/Unfinished.svelte";
import { model } from "../src/model.svelte";
window.__TAURI_INTERNALS__ = {
  invoke: (cmd, { options }) => window.testQuery(options),
};
model.rev = 0;
mount(Unfinished, {
  target: document.body,
  props: { today: window.day, query: "", edit: () => {} },
});
