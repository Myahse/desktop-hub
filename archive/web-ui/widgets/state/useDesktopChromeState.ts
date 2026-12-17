import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "@/lib/api";

export function useDesktopChromeState() {
  const [edit, setEdit] = useState(false);
  const [gallery, setGallery] = useState(false);
  const [panelOpen, setPanelOpen] = useState(false);

  const activateEdit = useCallback(async () => {
    setEdit(true);
    await api.setDesktopInteractive(true);
    await api.setSetting("desktop_edit", "0");
    // Editing captures every click on the widget layer, which sits above the Hub;
    // however edit mode was entered (Hub button or dock), step the Hub aside.
    void api.hideHub().catch(() => undefined);
  }, []);

  const deactivateEdit = useCallback(async () => {
    setEdit(false);
    setGallery(false);
    // forget it, or the next start would open straight back into edit mode
    await api.setSetting("desktop_edit", "0");
    await api.setDesktopInteractive(false);
  }, []);

  useEffect(() => {
    void (async () => {
      const pending = (await api.getSetting("desktop_edit")) ?? "";
      if (pending === "1") await activateEdit();
      const panel = (await api.getSetting("widget_panel_open")) ?? "";
      if (panel === "1") setPanelOpen(true);
    })();
  }, [activateEdit]);

  useEffect(() => {
    let disposed = false;
    const unsubs: Array<() => void> = [];
    void listen("desktop-enter-edit", () => {
      if (!disposed) void activateEdit();
    }).then((fn) => unsubs.push(fn));
    void listen("desktop-exit-edit", () => {
      if (!disposed) void deactivateEdit();
    }).then((fn) => unsubs.push(fn));
    void listen("desktop-open-gallery", () => {
      if (!disposed) {
        void activateEdit();
        setGallery(true);
      }
    }).then((fn) => unsubs.push(fn));
    void listen("desktop-toggle-panel", () => {
      if (!disposed) setPanelOpen((v) => !v);
    }).then((fn) => unsubs.push(fn));
    return () => {
      disposed = true;
      unsubs.forEach((fn) => fn());
    };
  }, [activateEdit, deactivateEdit]);

  useEffect(() => {
    void api.setSetting("widget_panel_open", panelOpen ? "1" : "0");
  }, [panelOpen]);

  return {
    edit,
    gallery,
    panelOpen,
    setGallery,
    setPanelOpen,
    activateEdit,
    deactivateEdit,
  };
}
