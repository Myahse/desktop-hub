import {
  currentMonitor,
  Effect,
  getCurrentWindow,
  LogicalPosition,
} from "@tauri-apps/api/window";
import { api } from "./api";

export type ResizeEdge =
  | "East"
  | "North"
  | "NorthEast"
  | "NorthWest"
  | "South"
  | "SouthEast"
  | "SouthWest"
  | "West";

const SNAP = 28;
const MARGIN = 12;

export async function applyGlass() {
  const win = getCurrentWindow();
  const surface = document.documentElement.dataset.surface;
  const isDesktopLayer = surface === "pin" || surface === "desktop" || surface === "shell";

  try {
    await win.setShadow(!isDesktopLayer);
  } catch {
    /* older webview */
  }

  // Desktop widget layer must stay fully transparent — tiles draw their own glass.
  if (isDesktopLayer) {
    try {
      await win.setEffects({ effects: [] });
    } catch {
      /* CSS handles tile glass */
    }
    return;
  }

  try {
    await win.setEffects({ effects: [Effect.Mica] });
  } catch {
    try {
      await win.setEffects({
        effects: [Effect.Acrylic],
        color: [16, 20, 18, 150],
      });
    } catch {
      try {
        await win.setEffects({ effects: [Effect.Blur] });
      } catch {
        /* CSS fallback remains */
      }
    }
  }
}

export async function beginResize(direction: ResizeEdge) {
  try {
    await getCurrentWindow().startResizeDragging(direction);
  } catch {
    /* ignore */
  }
}

export async function snapAndPersistPin() {
  const win = getCurrentWindow();
  const factor = await win.scaleFactor();
  const monitor = await currentMonitor();
  const pos = (await win.outerPosition()).toLogical(factor);
  const size = (await win.outerSize()).toLogical(factor);

  let x = pos.x;
  let y = pos.y;

  if (monitor) {
    const waPos = monitor.workArea.position.toLogical(monitor.scaleFactor);
    const waSize = monitor.workArea.size.toLogical(monitor.scaleFactor);
    const left = waPos.x;
    const top = waPos.y;
    const right = left + waSize.width;
    const bottom = top + waSize.height;

    if (x - left < SNAP) x = left + MARGIN;
    if (right - (x + size.width) < SNAP) x = right - size.width - MARGIN;
    if (y - top < SNAP) y = top + MARGIN;
    if (bottom - (y + size.height) < SNAP) y = bottom - size.height - MARGIN;
  }

  if (Math.abs(x - pos.x) > 0.5 || Math.abs(y - pos.y) > 0.5) {
    await win.setPosition(new LogicalPosition(x, y));
  }

  await Promise.all([
    api.setSetting("pin_x", String(Math.round(x))),
    api.setSetting("pin_y", String(Math.round(y))),
    api.setSetting("pin_w", String(Math.round(size.width))),
    api.setSetting("pin_h", String(Math.round(size.height))),
  ]);
}

