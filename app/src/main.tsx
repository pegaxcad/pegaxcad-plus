import { createRoot } from "react-dom/client";
import "@fontsource-variable/inter/wght.css";
import "@fontsource-variable/jetbrains-mono/wght.css";
import "./ui/tema.css";
import "./ui/style.css";
import { App } from "./ui/App";
import { tabsReset } from "./ui/api";
import { fontsReady } from "./ui/theme";

void Promise.all([fontsReady(), tabsReset().catch(() => {})]).then(() => createRoot(document.getElementById("root")!).render(<App />));
