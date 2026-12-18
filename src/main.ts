import "@fontsource-variable/inter/index.css";
import "./style.css";
import "./xbox.css";
import { mount } from "svelte";
import App from "./App.svelte";

const target = document.getElementById("app")!;
const launch = document.getElementById("launch")!;
mount(App, { target });

function dismiss() {
  clearTimeout(fallback);
  launch.remove();
  target.inert = false;
  document.removeEventListener("keydown", skip, true);
}
function skip(event: KeyboardEvent) {
  if (
    !["Escape", "Enter", " "].includes(event.key) ||
    document.querySelector("dialog[open]")
  )
    return;
  event.preventDefault();
  event.stopPropagation();
  dismiss();
}
const fallback = window.setTimeout(
  dismiss,
  matchMedia("(prefers-reduced-motion: reduce)").matches ? 540 : 1900,
);
launch.addEventListener("animationend", (event) => {
  if (event.animationName === "lt-exit") dismiss();
});
launch.addEventListener("click", dismiss);
document.addEventListener("keydown", skip, true);
