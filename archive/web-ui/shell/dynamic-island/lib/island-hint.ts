import { api } from "@/lib/api";

let lastIslandHint = "";

export function resetIslandHintCache() {
  lastIslandHint = "";
}

function collectIslandRects(anchorEl: HTMLElement) {
  const rects: DOMRect[] = [];
  rects.push(anchorEl.getBoundingClientRect());

  const sharedSelectors =
    ".macbar__island-row, .macbar__notif-orbs, .macbar__voice-wrap, .macbar__drop, .macbar__control-center";

  anchorEl.querySelectorAll<HTMLElement>(sharedSelectors).forEach((node) => {
    const box = node.getBoundingClientRect();
    if (box.width > 0 && box.height > 0) rects.push(box);
  });

  const pill =
    anchorEl.querySelector<HTMLElement>(".di-hub")
    ?? (anchorEl.classList.contains("macbar__minimal-shell") ? anchorEl : null)
    ?? anchorEl;
  rects.push(pill.getBoundingClientRect());

  if (pill.classList.contains("di-hub")) {
    const visibleLayer = pill.querySelector<HTMLElement>(".di-hub__layer.is-visible");
    const layerSelectors =
      ".di-hub__media-stack, .di-hub__idle-stack, .di-hub__actions, .di-hub__actions button, .di-island-controls, .di-island-controls button, .di-hub__preview-dismiss";
    (visibleLayer ?? pill)
      .querySelectorAll<HTMLElement>(layerSelectors)
      .forEach((node) => {
        const box = node.getBoundingClientRect();
        if (box.width > 0 && box.height > 0) rects.push(box);
      });
    // Gear sits outside the visible layer — always measure from the pill root.
    pill.querySelectorAll<HTMLElement>(".di-hub__gear").forEach((node) => {
      const box = node.getBoundingClientRect();
      if (box.width > 0 && box.height > 0) rects.push(box);
    });
  }

  return { pill, rects };
}

export function reportIslandHint(
  anchorEl: HTMLElement | null,
  controlsEl: HTMLElement | null,
  visible: boolean,
) {
  if (!visible || !anchorEl) {
    if (lastIslandHint !== "") {
      lastIslandHint = "";
      void api.setShellIslandHint(-1, -1, -1, -1);
    }
    return;
  }

  const { pill, rects } = collectIslandRects(anchorEl);
  const expanded =
    pill.classList.contains("is-expanded") || pill.classList.contains("di-hub--expanded");
  const pad = controlsEl ? 14 : expanded ? 24 : 10;

  if (expanded) {
    const pillBox = pill.getBoundingClientRect();
    const minH = pill.classList.contains("di-hub--idle") ? 84 : 92;
    if (pillBox.height < minH) {
      rects.push(
        new DOMRect(pillBox.left, pillBox.top, Math.max(pillBox.width, 200), minH),
      );
    }
  }

  if (controlsEl) rects.push(controlsEl.getBoundingClientRect());

  // The island sits flush with the top edge, so padding pushes the rect past 0. Clamp
  // instead of sending negatives: native code reads a negative edge as "no hint" and
  // would drop the hit zone, letting clicks on the open island fall through.
  const left = Math.max(0, Math.min(...rects.map((r) => r.left)) - pad);
  const top = Math.max(0, Math.min(...rects.map((r) => r.top)) - pad);
  const right = Math.max(...rects.map((r) => r.right)) + pad;
  const bottom = Math.max(...rects.map((r) => r.bottom)) + pad;
  const key = `${Math.round(left)}:${Math.round(top)}:${Math.round(right)}:${Math.round(bottom)}`;

  if (key === lastIslandHint) return;

  lastIslandHint = key;
  void api.setShellIslandHint(
    Math.round(left),
    Math.round(top),
    Math.round(right),
    Math.round(bottom),
  );
}
