import { api } from "@/lib/api";

/**
 * Who currently needs the shell to take every click (an open menu or popover).
 * The menu bar and the taskbar share one native switch, so each holds its own
 * claim: one closing its menu must not release the other's.
 */
const owners = new Set<string>();
let applied = false;

export function setShellCapture(owner: string, on: boolean) {
  if (on) owners.add(owner);
  else owners.delete(owner);
  const next = owners.size > 0;
  if (next === applied && !on) return;
  applied = next;
  void api.setShellControlsOpen(next);
}
