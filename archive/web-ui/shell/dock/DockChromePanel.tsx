import { useEffect, useMemo, useState } from "react";
import { api } from "@/lib/api";
import { DOCK_CHIPS, type DockChrome, type DockEdge, type DockSize, type DockSpan } from "@/shell/dock/dockChrome";
import { BAR_THEMES, START_COLORS, barThemeVars, startColorVars } from "@/shell/dock/bar/barThemes";
import { CapsuleGlyph } from "@/shell/dock/bar/BarBits";
import { CheckIcon } from "@/shell/icons";

type Props = {
  chrome: DockChrome;
  onChange: (next: DockChrome) => void;
};

const EDGES: { id: DockEdge; label: string }[] = [
  { id: "bottom", label: "Bottom" },
  { id: "top", label: "Top" },
  { id: "left", label: "Left" },
  { id: "right", label: "Right" },
];

const SIZES: { id: DockSize; label: string }[] = [
  { id: "small", label: "Small" },
  { id: "medium", label: "Medium" },
  { id: "large", label: "Large" },
];

function Toggle({
  label,
  hint,
  checked,
  onChange,
}: {
  label: string;
  hint?: string;
  checked: boolean;
  onChange: (next: boolean) => void;
}) {
  return (
    <label className="bar-settings__toggle">
      <span>
        {label}
        {hint ? <small>{hint}</small> : null}
      </span>
      <input type="checkbox" checked={checked} onChange={(e) => onChange(e.target.checked)} />
    </label>
  );
}

/**
 * The native taskbar (drawn by the app itself, no web page) or the web one. The
 * change applies the next time desktop mode starts.
 */
function NativeToggle() {
  const [on, setOn] = useState<boolean | null>(null);
  useEffect(() => {
    void api
      .getSetting("dock_native")
      .then((v) => setOn(v !== "0"))
      .catch(() => setOn(true));
  }, []);
  if (on == null) return null;
  return (
    <Toggle
      label="Native taskbar"
      hint="Drawn by the app itself for the smoothest motion. Applies next time desktop mode starts"
      checked={on}
      onChange={(next) => {
        setOn(next);
        void api.setSetting("dock_native", next ? "1" : "0");
      }}
    />
  );
}

/** Taskbar settings: look, place, what it shows. */
export function DockChromePanel({ chrome, onChange }: Props) {
  const vertical = chrome.edge === "left" || chrome.edge === "right";
  const set = (patch: Partial<DockChrome>) => onChange({ ...chrome, ...patch });
  const setSpan = (span: DockSpan) => set({ span });

  return (
    <div className="bar-settings">
      <p className="bar-pop__label">Theme</p>
      <div className="bar-settings__themes">
        {BAR_THEMES.map((theme) => (
          <button
            key={theme.id}
            type="button"
            className={`bar-settings__swatch${chrome.theme === theme.id ? " is-on" : ""}`}
            style={barThemeVars(theme.id)}
            onClick={() => set({ theme: theme.id })}
            title={theme.label}
            aria-label={`${theme.label} theme`}
            aria-pressed={chrome.theme === theme.id}
          >
            <span className="bar-settings__swatch-tile" />
            {chrome.theme === theme.id ? <CheckIcon size={12} /> : null}
          </button>
        ))}
      </div>
      <p className="bar-pop__label">Start button</p>
      <div className="bar-settings__starts">
        {START_COLORS.map((color) => (
          <button
            key={color.id}
            type="button"
            className={`bar-settings__start${chrome.startColor === color.id ? " is-on" : ""}`}
            style={startColorVars(color.id)}
            onClick={() => set({ startColor: color.id })}
            title={color.label}
            aria-label={`${color.label} Start button`}
            aria-pressed={chrome.startColor === color.id}
          >
            <CapsuleGlyph size={18} />
          </button>
        ))}
      </div>
      <p className="bar-pop__label">Size</p>
      <div className="bar-settings__row">
        {SIZES.map((size) => (
          <button
            key={size.id}
            type="button"
            className={chrome.size === size.id ? "is-on" : ""}
            onClick={() => set({ size: size.id })}
          >
            {size.label}
          </button>
        ))}
      </div>
      <p className="bar-pop__label">On the bar</p>
      <div className="bar-settings__chips">
        {DOCK_CHIPS.map((chip) => (
          <button
            key={chip.id}
            type="button"
            className={chrome.chips[chip.id] ? "is-on" : ""}
            aria-pressed={chrome.chips[chip.id]}
            onClick={() => set({ chips: { ...chrome.chips, [chip.id]: !chrome.chips[chip.id] } })}
          >
            {chip.label}
          </button>
        ))}
      </div>
      <LiveChips chrome={chrome} set={set} />
      <p className="bar-pop__label">Edge</p>
      <div className="bar-settings__row">
        {EDGES.map((edge) => (
          <button
            key={edge.id}
            type="button"
            className={chrome.edge === edge.id ? "is-on" : ""}
            onClick={() => set({ edge: edge.id })}
          >
            {edge.label}
          </button>
        ))}
      </div>
      <p className="bar-pop__label">Visibility</p>
      <div className="bar-settings__row">
        <button type="button" className={chrome.always ? "" : "is-on"} onClick={() => set({ always: false })}>
          Auto-hide
        </button>
        <button type="button" className={chrome.always ? "is-on" : ""} onClick={() => set({ always: true })}>
          Always visible
        </button>
      </div>
      <p className="bar-pop__label">{vertical ? "Height" : "Width"}</p>
      <div className="bar-settings__row">
        <button type="button" className={chrome.span === "floating" ? "is-on" : ""} onClick={() => setSpan("floating")}>
          Floating
        </button>
        <button type="button" className={chrome.span === "full" ? "is-on" : ""} onClick={() => setSpan("full")}>
          {vertical ? "Full height" : "Full width"}
        </button>
      </div>
      <Toggle
        label="Music colours"
        hint="The bar glows with the album cover and moves with the sound"
        checked={chrome.ambient}
        onChange={(ambient) => set({ ambient })}
      />
      <Toggle
        label="Live lyrics"
        hint="In the floating player; looks the song up on lrclib.net"
        checked={chrome.lyrics}
        onChange={(lyrics) => set({ lyrics })}
      />
      <NativeToggle />
      {chrome.always && chrome.edge === "bottom" ? (
        <Toggle
          label="Keep windows above the bar"
          hint="Maximized windows end where the bar starts"
          checked={chrome.reserve}
          onChange={(reserve) => set({ reserve })}
        />
      ) : null}
    </div>
  );
}

type LiveInfo = { id: string; label: string; group: string };

/** Live chips: the ones on the bar (in order, movable), and a searchable list to add more. */
function LiveChips({ chrome, set }: { chrome: DockChrome; set: (patch: Partial<DockChrome>) => void }) {
  const [catalog, setCatalog] = useState<LiveInfo[]>([]);
  const [adding, setAdding] = useState(false);
  const [q, setQ] = useState("");
  useEffect(() => {
    void api.liveChipCatalog().then(setCatalog).catch(() => setCatalog([]));
  }, []);
  const label = (id: string) => catalog.find((c) => c.id === id)?.label ?? id;
  const live = chrome.live;
  const move = (i: number, by: number) => {
    const j = i + by;
    if (j < 0 || j >= live.length) return;
    const next = [...live];
    [next[i], next[j]] = [next[j], next[i]];
    set({ live: next });
  };
  const toggle = (id: string) => set({ live: live.includes(id) ? live.filter((x) => x !== id) : [...live, id].slice(0, 24) });
  const groups = useMemo(() => {
    const s = q.trim().toLowerCase();
    const m = new Map<string, LiveInfo[]>();
    for (const c of catalog) {
      if (s && !c.label.toLowerCase().includes(s) && !c.group.toLowerCase().includes(s)) continue;
      m.set(c.group, [...(m.get(c.group) ?? []), c]);
    }
    return [...m.entries()];
  }, [catalog, q]);
  const weather = live.some((id) => id.startsWith("weather."));
  return (
    <>
      <p className="bar-pop__label">
        Live chips <span className="bar-live__count">{catalog.length ? `${live.length} of ${catalog.length}` : ""}</span>
      </p>
      <div className="bar-live__picked">
        {live.length === 0 ? <span className="bar-live__empty">None yet: add CPU, world clocks, weather, countdowns…</span> : null}
        {live.map((id, i) => (
          <span key={id} className="bar-live__pill">
            <button type="button" aria-label="Move left" onClick={() => move(i, -1)} disabled={i === 0}>
              ‹
            </button>
            <span>{label(id)}</span>
            <button type="button" aria-label="Move right" onClick={() => move(i, 1)} disabled={i === live.length - 1}>
              ›
            </button>
            <button type="button" aria-label="Remove" onClick={() => toggle(id)}>
              ×
            </button>
          </span>
        ))}
      </div>
      {weather ? (
        <input
          className="bar-live__city"
          placeholder="City for weather chips (e.g. Paris)"
          value={chrome.liveCity}
          onChange={(e) => set({ liveCity: e.target.value })}
        />
      ) : null}
      <button type="button" className="bar-live__add" onClick={() => setAdding((a) => !a)}>
        {adding ? "Done adding" : "＋ Add chips"}
      </button>
      {adding ? (
        <div className="bar-live__catalog">
          <input className="bar-live__search" placeholder="Search chips" value={q} autoFocus onChange={(e) => setQ(e.target.value)} />
          {groups.map(([group, items]) => (
            <div key={group} className="bar-live__group">
              <p>{group}</p>
              <div className="bar-settings__chips">
                {items.map((c) => (
                  <button key={c.id} type="button" className={live.includes(c.id) ? "is-on" : ""} aria-pressed={live.includes(c.id)} onClick={() => toggle(c.id)}>
                    {c.label}
                  </button>
                ))}
              </div>
            </div>
          ))}
        </div>
      ) : null}
    </>
  );
}
