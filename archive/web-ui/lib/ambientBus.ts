import { api } from "./api";
import { averageImageColor, hashToColor } from "./color";

let enabledCache: boolean | null = null;
let lastKey = "";
let lastAt = 0;

export async function refreshAmbientEnabled(): Promise<boolean> {
  try {
    const s = await api.getAmbientStatus();
    enabledCache = s.settings.enabled;
    return enabledCache;
  } catch {
    enabledCache = false;
    return false;
  }
}

export function setAmbientEnabledCache(on: boolean) {
  enabledCache = on;
}

async function ensureEnabled(): Promise<boolean> {
  if (enabledCache == null) {
    return refreshAmbientEnabled();
  }
  return enabledCache;
}

function throttle(key: string, ms: number): boolean {
  const now = Date.now();
  if (key === lastKey && now - lastAt < ms) return false;
  lastKey = key;
  lastAt = now;
  return true;
}

export async function ambientFromImage(
  src: string | null | undefined,
  reason: string,
  seed = reason,
) {
  if (!(await ensureEnabled())) return;
  if (!throttle(`${reason}:${src ?? seed}`, 4000)) return;

  let color = hashToColor(seed);
  if (src) {
    const avg = await averageImageColor(src);
    if (avg) color = avg;
  }
  try {
    await api.applyAmbientColor(color.r, color.g, color.b, reason);
  } catch {
    /* ambient off mid-flight */
  }
}

export async function ambientPulse(kind: string) {
  if (!(await ensureEnabled())) return;
  if (!throttle(`pulse:${kind}`, 2500)) return;
  try {
    await api.pulseAmbient(kind);
  } catch {
    /* ignore */
  }
}
