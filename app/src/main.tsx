import { createRoot } from "react-dom/client";
import "@fontsource-variable/inter/wght.css";
import "@fontsource-variable/jetbrains-mono/wght.css";
import "./ui/tema.css";
import "./ui/style.css";
import { App } from "./ui/App";
import { tabsReset } from "./ui/api";
import { Guard, report, watchFaults } from "./ui/faults";
import { fontsReady } from "./ui/theme";

watchFaults();
// sınırın yakaladığını sınır yazar; hiçbir sınırın yakalamadığı da günlüğe girer
const root = createRoot(document.getElementById("root")!, { onUncaughtError: (e) => report("arayüz", e), onCaughtError: () => {} });
void Promise.all([fontsReady(), tabsReset().catch(() => {})]).then(() => root.render(<Guard part="app" className="whole"><App /></Guard>));
