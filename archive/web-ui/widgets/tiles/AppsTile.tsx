import { useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { api, type InstalledApp } from "@/lib/api";

// —— Shared: the installed apps (read once), their icons (each read once), how often you open each ——
let appsOnce: Promise<InstalledApp[]> | null = null;
const icons = new Map<string, Promise<string | null>>();
const USES_KEY = "lucent.appUses";

function readUses(): Record<string, number> {
  try {
    return JSON.parse(localStorage.getItem(USES_KEY) ?? "{}") as Record<string, number>;
  } catch {
    return {};
  }
}

function launch(app: InstalledApp) {
  const uses = readUses();
  uses[app.path] = (uses[app.path] ?? 0) + 1;
  localStorage.setItem(USES_KEY, JSON.stringify(uses));
  void api.openDesktopItem(app.path).catch(() => undefined);
}

/** Most-used first, then A→Z. */
function byUse(list: InstalledApp[]) {
  const uses = readUses();
  return [...list].sort((a, b) => (uses[b.path] ?? 0) - (uses[a.path] ?? 0) || a.name.localeCompare(b.name));
}

function useInstalledApps() {
  const [apps, setApps] = useState<InstalledApp[] | null>(null);
  useEffect(() => {
    let alive = true;
    appsOnce ??= api.listInstalledApps().catch(() => []);
    void appsOnce.then((a) => alive && setApps(a));
    return () => {
      alive = false;
    };
  }, []);
  return apps;
}

/** The app's real icon, sharp (128px from the shell), or a game's Steam cover art. */
function useIcon(path: string) {
  const [src, setSrc] = useState<string | null>(null);
  useEffect(() => {
    if (!path) return;
    let alive = true;
    if (!icons.has(path)) icons.set(path, api.getDesktopIcon(path, "app").catch(() => null));
    void icons.get(path)!.then((s) => alive && setSrc(s ?? null));
    return () => {
      alive = false;
    };
  }, [path]);
  return src;
}

/** Live size of an element, to fit as many icons as the widget holds. */
function useSize<T extends HTMLElement>() {
  const ref = useRef<T>(null);
  const [size, setSize] = useState({ w: 0, h: 0 });
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const ro = new ResizeObserver(([e]) => setSize({ w: e.contentRect.width, h: e.contentRect.height }));
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  return [ref, size] as const;
}

const GROUP_NAMES: Record<string, string> = {
  games: "Games",
  browsers: "Browsers",
  dev: "Dev tools",
  social: "Social",
  media: "Media",
  creative: "Creative",
  office: "Office",
  utilities: "Utilities",
  other: "Other",
  custom: "My apps",
};
const LETTER_TINTS = ["#5b8def", "#8b5cf6", "#14b8a6", "#f97316", "#ef4444", "#22c55e", "#eab308", "#ec4899"];

/** An app's picture: its real icon; a game's cover art cut to a rounded square; or its initial. */
function Icon({ app }: { app: InstalledApp }) {
  const src = useIcon(app.path);
  if (src?.startsWith("data:image/jpeg")) {
    return (
      <span className="dta-icon dta-icon--cover">
        <img src={src} alt="" draggable={false} />
      </span>
    );
  }
  if (src) {
    return (
      <span className="dta-icon">
        <img src={src} alt="" draggable={false} />
      </span>
    );
  }
  const tint = LETTER_TINTS[app.name.charCodeAt(0) % LETTER_TINTS.length];
  return (
    <span className="dta-icon dta-icon--letter" style={{ "--tint": tint } as CSSProperties}>
      {app.name.slice(0, 1)}
    </span>
  );
}

function useLaunch(app: InstalledApp, edit?: boolean) {
  const [bounce, setBounce] = useState(false);
  const open = (e: React.MouseEvent) => {
    e.stopPropagation();
    if (edit) return;
    setBounce(true);
    window.setTimeout(() => setBounce(false), 700);
    launch(app);
  };
  return [bounce, open] as const;
}

function GridApp({ app, edit, label }: { app: InstalledApp; edit?: boolean; label: boolean }) {
  const [bounce, open] = useLaunch(app, edit);
  return (
    <button type="button" className={`dta-app${bounce ? " is-launching" : ""}`} title={app.name} onClick={open}>
      <Icon app={app} />
      {label ? <span className="dta-app__name">{app.name}</span> : null}
    </button>
  );
}

function DockApp({ app, edit, scale }: { app: InstalledApp; edit?: boolean; scale: number }) {
  const [bounce, open] = useLaunch(app, edit);
  return (
    <button
      type="button"
      className={`dta-dock__app${bounce ? " is-launching" : ""}`}
      style={{ "--mag": scale } as CSSProperties}
      onClick={open}
      aria-label={app.name}
    >
      <span className="dta-dock__label">{app.name}</span>
      <Icon app={app} />
    </button>
  );
}

/** A floating panel above everything, for picking apps or seeing a whole group. */
function Panel({
  title,
  onClose,
  children,
  search,
  onSearch,
}: {
  title: string;
  onClose: () => void;
  children: ReactNode;
  search?: string;
  onSearch?: (q: string) => void;
}) {
  useEffect(() => {
    // Esc closes this panel only, not edit mode
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      e.stopImmediatePropagation();
      onClose();
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [onClose]);
  return createPortal(
    <div
      className="dtx-panel-layer"
      onClick={(e) => {
        e.stopPropagation();
        if (e.target === e.currentTarget) onClose();
      }}
      onPointerDown={(e) => e.stopPropagation()}
    >
      <div className="dtx-panel" role="dialog" aria-label={title}>
        <header className="dtx-panel__head">
          <strong>{title}</strong>
          <button type="button" className="dtx-panel__done" onClick={onClose}>
            Done
          </button>
        </header>
        {onSearch ? (
          <input className="dtx-panel__search" placeholder="Search apps" value={search} autoFocus onChange={(e) => onSearch(e.target.value)} />
        ) : null}
        <div className="dtx-panel__grid">{children}</div>
      </div>
    </div>,
    document.body,
  );
}

function Picker({
  apps,
  chosen,
  multi,
  onToggle,
  onClose,
}: {
  apps: InstalledApp[];
  chosen: Set<string>;
  multi: boolean;
  onToggle: (path: string) => void;
  onClose: () => void;
}) {
  const [q, setQ] = useState("");
  // picked ones first; the order is fixed when the panel opens, so ticking doesn't reshuffle
  const [order] = useState(() => new Set(chosen));
  const list = useMemo(() => {
    const s = q.trim().toLowerCase();
    return apps
      .filter((a) => !s || a.name.toLowerCase().includes(s) || a.category.includes(s))
      .sort((a, b) => Number(order.has(b.path)) - Number(order.has(a.path)) || a.name.localeCompare(b.name));
  }, [apps, q, order]);
  return (
    <Panel title={multi ? `Choose apps · ${chosen.size} picked` : "Choose an app"} onClose={onClose} search={q} onSearch={setQ}>
      {list.map((a) => (
        <button
          key={a.path}
          type="button"
          className={`dtx-pick${chosen.has(a.path) ? " is-on" : ""}`}
          title={a.name}
          onClick={() => {
            onToggle(a.path);
            if (!multi) onClose();
          }}
        >
          <Icon app={a} />
          <span className="dta-app__name">{a.name}</span>
          <span className="dtx-pick__check" aria-hidden="true">
            ✓
          </span>
        </button>
      ))}
    </Panel>
  );
}

/** The Dock shelf: one row of icons that swell under the pointer, like the macOS Dock. */
function Dock({ apps, edit, cap, onMore }: { apps: InstalledApp[]; edit?: boolean; cap: number; onMore: () => void }) {
  const [mouseX, setMouseX] = useState<number | null>(null);
  const rowRef = useRef<HTMLDivElement>(null);
  const overflow = apps.length > cap ? apps.length - (cap - 1) : 0;
  const visible = overflow ? apps.slice(0, cap - 1) : apps;
  const count = visible.length + (overflow ? 1 : 0);
  // each icon swells by how near the pointer is to its centre
  const scales = useMemo(() => {
    const row = rowRef.current;
    if (mouseX === null || !row) return new Array(count).fill(1) as number[];
    const kids = Array.from(row.children) as HTMLElement[];
    return kids.map((k) => {
      const c = k.offsetLeft + k.offsetWidth / 2;
      const d = Math.abs(mouseX - c) / 70;
      return 1 + 0.45 * Math.max(0, Math.cos(Math.min(d, 1.57)));
    });
  }, [mouseX, count]);
  return (
    <div
      className="dta-dock"
      onMouseMove={(e) => {
        const r = rowRef.current?.getBoundingClientRect();
        if (r) setMouseX(e.clientX - r.left);
      }}
      onMouseLeave={() => setMouseX(null)}
    >
      <div className="dta-dock__shelf" />
      <div className="dta-dock__row" ref={rowRef}>
        {visible.map((a, i) => (
          <DockApp key={a.path} app={a} edit={edit} scale={scales[i] ?? 1} />
        ))}
        {overflow ? (
          <button
            type="button"
            className="dta-dock__app"
            style={{ "--mag": scales[count - 1] ?? 1 } as CSSProperties}
            aria-label={`${overflow} more`}
            onClick={(e) => {
              e.stopPropagation();
              if (!edit) onMore();
            }}
          >
            <span className="dta-dock__label">{overflow} more</span>
            <span className="dta-icon dta-icon--more">+{overflow}</span>
          </button>
        ) : null}
      </div>
    </div>
  );
}

/** A group of apps: one type (games, browsers, dev…) filled in by itself, or the ones you pick. */
export function AppsTile({
  group,
  paths,
  edit,
  layout = "grid",
  onPathsChange,
  onLayoutChange,
}: {
  group: string;
  paths: string[];
  edit?: boolean;
  layout?: "grid" | "dock";
  onPathsChange?: (paths: string[]) => void;
  onLayoutChange?: (layout: "grid" | "dock") => void;
}) {
  const apps = useInstalledApps();
  const [picking, setPicking] = useState(false);
  const [showAll, setShowAll] = useState(false);
  const [bodyRef, size] = useSize<HTMLDivElement>();
  const custom = group === "custom";
  const name = GROUP_NAMES[group] ?? GROUP_NAMES.other;

  const shown = useMemo(() => {
    if (!apps) return [];
    if (!custom) return byUse(apps.filter((a) => a.category === group));
    const byPath = new Map(apps.map((a) => [a.path, a]));
    return paths.map((p) => byPath.get(p)).filter((a): a is InstalledApp => Boolean(a));
  }, [apps, custom, group, paths]);

  // grid: big icons (56) with names, or icons alone when the widget is short
  const compact = size.h > 0 && size.h < 96;
  // (matches the CSS: 52px icon + 5 gap + 13px name; 46px alone; 6px between)
  const itemW = compact ? 50 : 60;
  const itemH = compact ? 48 : 70;
  const cols = Math.max(1, Math.floor((size.w + 6) / (itemW + 6)));
  const rows = Math.max(1, Math.floor((size.h + 6) / (itemH + 6)));
  const gridCap = cols * rows;
  const gridOverflow = shown.length > gridCap ? shown.length - (gridCap - 1) : 0;
  const gridVisible = gridOverflow ? shown.slice(0, gridCap - 1) : shown;
  // dock: one row of 52px icons with 6px between
  const dockCap = Math.max(1, Math.floor((size.w - 8) / 58));

  return (
    <div className={`dta${layout === "dock" ? " dta--dock" : ""}`}>
      <header className="dta__head">
        <span className="dta__title">{name}</span>
        {edit ? (
          <span className="dta__tools" onClick={(e) => e.stopPropagation()}>
            <span className="dta__seg" role="group" aria-label="Layout">
              <button type="button" className={layout === "grid" ? "is-on" : ""} onClick={() => onLayoutChange?.("grid")}>
                Grid
              </button>
              <button type="button" className={layout === "dock" ? "is-on" : ""} onClick={() => onLayoutChange?.("dock")}>
                Dock
              </button>
            </span>
            {custom ? (
              <button type="button" className="dta__choose" onClick={() => setPicking(true)}>
                Choose…
              </button>
            ) : null}
          </span>
        ) : null}
      </header>

      <div ref={bodyRef} className="dta__body">
        {!apps ? (
          <p className="dta__empty">Finding your apps…</p>
        ) : shown.length === 0 ? (
          <p className="dta__empty">
            {custom ? (edit ? "Press Choose… to add apps" : "Edit widgets to add apps") : `No ${name.toLowerCase()} found`}
          </p>
        ) : layout === "dock" ? (
          <Dock apps={shown} edit={edit} cap={dockCap} onMore={() => setShowAll(true)} />
        ) : (
          <div className={`dta-grid${compact ? " dta-grid--compact" : ""}`} style={{ gridTemplateColumns: `repeat(${cols}, minmax(0, 1fr))` }}>
            {gridVisible.map((a) => (
              <GridApp key={a.path} app={a} edit={edit} label={!compact} />
            ))}
            {gridOverflow ? (
              <button
                type="button"
                className="dta-app"
                title={`${gridOverflow} more`}
                onClick={(e) => {
                  e.stopPropagation();
                  if (!edit) setShowAll(true);
                }}
              >
                <span className="dta-icon dta-icon--more">+{gridOverflow}</span>
                {!compact ? <span className="dta-app__name">More</span> : null}
              </button>
            ) : null}
          </div>
        )}
      </div>

      {showAll ? (
        <Panel title={name} onClose={() => setShowAll(false)}>
          {shown.map((a) => (
            <GridApp key={a.path} app={a} label />
          ))}
        </Panel>
      ) : null}
      {picking && apps ? (
        <Picker
          apps={apps}
          multi
          chosen={new Set(paths)}
          onToggle={(p) => onPathsChange?.(paths.includes(p) ? paths.filter((x) => x !== p) : [...paths, p])}
          onClose={() => setPicking(false)}
        />
      ) : null}
    </div>
  );
}

/** One app on its own: its big icon with its name, floating on the wallpaper; pick it while editing. */
export function AppTile({ path, edit, onPick }: { path: string; edit?: boolean; onPick?: (path: string) => void }) {
  const apps = useInstalledApps();
  const app = apps?.find((a) => a.path === path);
  const [picking, setPicking] = useState(false);

  return (
    <div className="dta-single">
      {app ? <SingleApp app={app} edit={edit} /> : <p className="dta__empty">{apps ? (edit ? "Pick an app" : "Edit widgets to pick an app") : "…"}</p>}
      {edit && apps ? (
        <button
          type="button"
          className="dta__choose dta-single__pick"
          onClick={(e) => {
            e.stopPropagation();
            setPicking(true);
          }}
        >
          {app ? "Change…" : "Choose…"}
        </button>
      ) : null}
      {picking && apps ? (
        <Picker apps={apps} multi={false} chosen={new Set(path ? [path] : [])} onToggle={(p) => onPick?.(p)} onClose={() => setPicking(false)} />
      ) : null}
    </div>
  );
}

function SingleApp({ app, edit }: { app: InstalledApp; edit?: boolean }) {
  const [bounce, open] = useLaunch(app, edit);
  return (
    <button type="button" className={`dta-single__app${bounce ? " is-launching" : ""}`} onClick={open} title={app.name}>
      <Icon app={app} />
      <span className="dta-single__text">
        <strong>{app.name}</strong>
        <span>{GROUP_NAMES[app.category] ?? "App"}</span>
      </span>
    </button>
  );
}
