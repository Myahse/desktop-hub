import { useEffect, useState } from "react";
import { api, type ShijimaStatus } from "@/lib/api";

/** Our Shijima's switch: Momo (and any other mascots you picked) out on the desktop, or away. */
export function ShijimaTile({ edit }: { edit?: boolean }) {
  const [status, setStatus] = useState<ShijimaStatus | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let alive = true;
    const read = () =>
      void api
        .shijimaStatus()
        .then((s) => alive && setStatus(s))
        .catch(() => undefined);
    read();
    const t = window.setInterval(read, 4000);
    return () => {
      alive = false;
      window.clearInterval(t);
    };
  }, []);

  const on = status?.enabled ?? false;
  const names = status?.mascots?.length ? status.mascots.join(", ") : "Momo";

  return (
    <div className={`dt-shijima${on ? " is-on" : ""}`}>
      <img className="dt-shijima__art" src={on ? "/shijima/momo.png" : "/shijima/momo-sit.png"} alt="" draggable={false} />
      <div className="dt-shijima__text">
        <strong>{on ? "Out playing" : "Napping"}</strong>
        <span>{names}</span>
      </div>
      <button
        type="button"
        className="dt-shijima__toggle"
        disabled={busy || edit}
        onClick={(e) => {
          e.stopPropagation();
          setBusy(true);
          void api
            .shijimaSetEnabled(!on)
            .then(setStatus)
            .finally(() => setBusy(false));
        }}
      >
        {on ? "Put away" : "Let them out"}
      </button>
    </div>
  );
}
