import { mount } from "svelte";
import App from "./App.svelte";
import "@fontsource-variable/inter";
import "./app.css";

// The window is transparent behind the sidebar on macOS (vibrancy, tauri.conf.json).
if (/Mac/.test(navigator.platform)) document.documentElement.dataset.vibrancy = "true";

mount(App, { target: document.getElementById("app")! });
