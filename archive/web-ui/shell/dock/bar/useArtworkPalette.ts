import { useEffect, useState } from "react";

/**
 * Up to three colours from an album cover, for tinting the bar and the player.
 *
 * Method after Lucent's ambient.ts: sample the cover at 32×32, keep pixels that
 * are neither too dark, too light nor too grey (in OKLCH), weigh them by chroma
 * into 18 hue bins, keep the heavy bins, and return hues at least 35° apart,
 * each re-lit to the same lightness so any of them reads well on the bar.
 */
export type ArtworkPalette = string[];

const SAMPLE = 32;
const BINS = 18;
const MIN_SHARE = 0.06;
const MIN_HUE_GAP = 35;
const OUT_L = 0.7;
const MAX_C = 0.16;

const cache = new Map<string, ArtworkPalette>();

function linear(c: number) {
  const v = c / 255;
  return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
}

function toOklab(r: number, g: number, b: number) {
  const lr = linear(r);
  const lg = linear(g);
  const lb = linear(b);
  const l = Math.cbrt(0.4122214708 * lr + 0.5363325363 * lg + 0.0514459929 * lb);
  const m = Math.cbrt(0.2119034982 * lr + 0.6806995451 * lg + 0.1073969566 * lb);
  const s = Math.cbrt(0.0883024619 * lr + 0.2817188376 * lg + 0.6299787005 * lb);
  return {
    L: 0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    a: 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
    b: 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
  };
}

function hueGap(a: number, b: number) {
  const d = Math.abs(a - b) % 360;
  return d > 180 ? 360 - d : d;
}

function extract(data: Uint8ClampedArray): ArtworkPalette {
  const bins = Array.from({ length: BINS }, () => ({ weight: 0, a: 0, b: 0, c: 0 }));
  let total = 0;
  for (let i = 0; i < data.length; i += 4) {
    if (data[i + 3] < 200) continue;
    const { L, a, b } = toOklab(data[i], data[i + 1], data[i + 2]);
    const c = Math.hypot(a, b);
    if (L < 0.28 || L > 0.94 || c < 0.05) continue;
    const hue = (Math.atan2(b, a) * 180) / Math.PI;
    const bin = bins[Math.floor((((hue % 360) + 360) % 360) / (360 / BINS)) % BINS];
    bin.weight += c;
    bin.a += a * c;
    bin.b += b * c;
    bin.c += c * c;
    total += c;
  }
  if (total <= 0) return [];
  const picked: { hue: number; c: number }[] = [];
  bins
    .filter((bin) => bin.weight / total >= MIN_SHARE)
    .sort((x, y) => y.weight - x.weight)
    .forEach((bin) => {
      if (picked.length >= 3) return;
      const hue = (((Math.atan2(bin.b, bin.a) * 180) / Math.PI) + 360) % 360;
      if (picked.some((p) => hueGap(p.hue, hue) < MIN_HUE_GAP)) return;
      picked.push({ hue, c: bin.c / bin.weight });
    });
  return picked.map(
    ({ hue, c }) => `oklch(${OUT_L} ${Math.min(c * 1.1, MAX_C).toFixed(3)} ${hue.toFixed(1)})`,
  );
}

function load(src: string): Promise<ArtworkPalette> {
  const hit = cache.get(src);
  if (hit) return Promise.resolve(hit);
  return new Promise((resolve) => {
    const img = new Image();
    img.onload = () => {
      try {
        const canvas = document.createElement("canvas");
        canvas.width = SAMPLE;
        canvas.height = SAMPLE;
        const ctx = canvas.getContext("2d", { willReadFrequently: true });
        if (!ctx) return resolve([]);
        ctx.drawImage(img, 0, 0, SAMPLE, SAMPLE);
        const palette = extract(ctx.getImageData(0, 0, SAMPLE, SAMPLE).data);
        if (cache.size > 24) cache.delete(cache.keys().next().value as string);
        cache.set(src, palette);
        resolve(palette);
      } catch {
        resolve([]);
      }
    };
    img.onerror = () => resolve([]);
    img.src = src;
  });
}

export function useArtworkPalette(artwork: string | null | undefined): ArtworkPalette {
  const [palette, setPalette] = useState<ArtworkPalette>([]);
  useEffect(() => {
    const src = artwork?.trim();
    if (!src) {
      setPalette([]);
      return;
    }
    let alive = true;
    void load(src).then((next) => {
      if (alive) setPalette(next);
    });
    return () => {
      alive = false;
    };
  }, [artwork]);
  return palette;
}
