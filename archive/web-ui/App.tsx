import { DesktopShell } from "./shell";
import { DesktopWidgets } from "./widgets";
import "./App.css";
import "@/shell/styles/shell-chrome.css";
import "@/shell/dynamic-island/styles/dynamic-island.css";

declare global {
  interface Window {
    __HUB_PIN__?: boolean;
    __HUB_SHELL__?: boolean;
  }
}

function App() {
  const params = new URLSearchParams(window.location.search);
  const isShell = window.__HUB_SHELL__ === true || params.get("window") === "shell";
  const isPin = window.__HUB_PIN__ === true || params.get("window") === "pin";
  if (isShell) {
    document.documentElement.dataset.surface = "shell";
    return <DesktopShell />;
  }
  if (isPin) {
    // Desktop widgets are drawn natively now (src-tauri/src/native_desk): this layer stays empty.
    document.documentElement.dataset.surface = "desktop";
    void DesktopWidgets;
    return null;
  }
  // The Hub is native now (src-tauri/src/native_hub); this page only serves the
  // desktop layers above.
  return null;
}

export default App;
