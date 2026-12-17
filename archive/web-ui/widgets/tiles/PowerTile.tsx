import type { ReactNode } from "react";
import { api } from "@/lib/api";
import {
  DEFAULT_POWER_ACTIONS,
  POWER_ACTION_META,
  type PowerActionId,
} from "../types";

type Props = {
  actions?: PowerActionId[];
};

/** One stroke family (24px grid, 1.6 stroke, round caps) so the row reads as a set. */
const ICONS: Record<PowerActionId, ReactNode> = {
  lock: (
    <>
      <rect x="5" y="11" width="14" height="9.5" rx="2.5" />
      <path d="M8 11V8a4 4 0 0 1 8 0v3" />
    </>
  ),
  sleep: <path d="M19.5 14.5A7.5 7.5 0 0 1 9.5 4.5a7.5 7.5 0 1 0 10 10Z" />,
  logout: (
    <>
      <path d="M14 4.5H7.5a2 2 0 0 0-2 2v11a2 2 0 0 0 2 2H14" />
      <path d="M11 12h9M17 8.5l3.5 3.5-3.5 3.5" />
    </>
  ),
  restart: (
    <>
      <path d="M19.5 12a7.5 7.5 0 1 1-2.2-5.3" />
      <path d="M19.5 4.5v4h-4" />
    </>
  ),
  shutdown: (
    <>
      <path d="M12 3.5V12" />
      <path d="M7.2 6.6a7.5 7.5 0 1 0 9.6 0" />
    </>
  ),
};

function confirmPowerAction(id: PowerActionId) {
  if (id === "shutdown" && !window.confirm("Shut down this PC now?")) return false;
  if (id === "restart" && !window.confirm("Restart this PC now?")) return false;
  return true;
}

export function PowerTile({ actions }: Props) {
  const list = actions?.length ? actions : DEFAULT_POWER_ACTIONS;

  return (
    <div className="dt-power">
      {list.map((id) => {
        const meta = POWER_ACTION_META[id];
        return (
          <button
            key={id}
            type="button"
            className={`dt-power__btn${meta.danger ? " is-danger" : ""}`}
            title={meta.label}
            onClick={(e) => {
              e.stopPropagation();
              if (!confirmPowerAction(id)) return;
              void api.powerAction(id);
            }}
          >
            <svg viewBox="0 0 24 24" aria-hidden="true" className="dt-power__icon">
              {ICONS[id]}
            </svg>
            <span className="dt-power__label">{meta.label}</span>
          </button>
        );
      })}
    </div>
  );
}
