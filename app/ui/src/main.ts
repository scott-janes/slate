import { mount } from "svelte";
import App from "./App.svelte";
import { os } from "./lib/platform";
import "@fontsource-variable/inter";
import "./app.css";

// The window is transparent behind the sidebar on macOS (vibrancy, tauri.macos.conf.json).
if (os() === "mac") document.documentElement.dataset.vibrancy = "true";

mount(App, { target: document.getElementById("app")! });
