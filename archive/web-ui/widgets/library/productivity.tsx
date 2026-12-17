import "./productivity.css";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useEffect, useRef, useState, type CSSProperties, type ReactNode, type SyntheticEvent } from "react";
import { api } from "@/lib/api";
import type { EventItem, MailMessage, Note } from "@/lib/types";
import type { LibProps, LibWidget } from "./types";
import { Bar, Field, Panel, Ring, TINT, fmtDuration, pad2, useStored } from "./shared";

// —— Helpers ——

type Setter<T> = (v: T | ((p: T) => T)) => void;

/** Saved state for a tile; in the gallery an in-memory copy seeded with sample data. */
function useLocal<T>(p: Pick<LibProps, "tileId" | "preview">, key: string, init: T, sample?: T): [T, Setter<T>] {
  const [stored, setStored] = useStored<T>(p.preview ? "gallery-preview" : p.tileId, key, init);
  const [mem, setMem] = useState<T>(sample ?? init);
  return p.preview ? [mem, setMem] : [stored, setStored];
}

const halt = (e: SyntheticEvent) => e.stopPropagation();
/** Keeps the desktop from treating a control's clicks/keys as its own (not while editing). */
const live = (edit: boolean) =>
  edit ? {} : { onPointerDown: halt, onMouseDown: halt, onDoubleClick: halt, onKeyDown: halt, onKeyUp: halt };

const dayKey = (d: Date) => `${d.getFullYear()}-${pad2(d.getMonth() + 1)}-${pad2(d.getDate())}`;
const addDays = (d: Date, n: number) => {
  const x = new Date(d);
  x.setDate(x.getDate() + n);
  return x;
};
const startOfDay = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate());
const uid = () => Math.random().toString(36).slice(2, 10);
const pick = (style: string, ids: string[]) => (ids.includes(style) ? style : ids[0]);
const num = (v: unknown, fallback: number) => {
  const n = Number(v);
  return Number.isFinite(n) && n > 0 ? n : fallback;
};
const cls = (...parts: (string | false | null | undefined)[]) => parts.filter(Boolean).join(" ");

/** A button that does nothing while widgets are being arranged. */
function Btn({ edit, onPress, className, title, style, children }: { edit: boolean; onPress: () => void; className?: string; title?: string; style?: CSSProperties; children: ReactNode }) {
  return (
    <button
      type="button"
      className={cls("pw-btn", className)}
      title={title}
      style={style}
      tabIndex={edit ? -1 : 0}
      {...live(edit)}
      onClick={(e) => {
        e.stopPropagation();
        if (!edit) onPress();
      }}
    >
      {children}
    </button>
  );
}

/** One-line input that adds an entry on Enter. */
function AddInput({ edit, placeholder, onAdd, className }: { edit: boolean; placeholder: string; onAdd: (text: string) => void; className?: string }) {
  const [v, setV] = useState("");
  return (
    <input
      className={cls("pw-input", className)}
      value={v}
      placeholder={placeholder}
      disabled={edit}
      {...live(edit)}
      onClick={halt}
      onChange={(e) => setV(e.target.value)}
      onKeyDown={(e) => {
        e.stopPropagation();
        if (e.key === "Enter" && v.trim()) {
          onAdd(v.trim());
          setV("");
        } else if (e.key === "Escape") {
          setV("");
          e.currentTarget.blur();
        }
      }}
    />
  );
}

function Check({ on, color = TINT.green }: { on: boolean; color?: string }) {
  return (
    <span className={cls("pw-check", on && "is-on")} style={on ? { background: color, borderColor: color } : undefined}>
      {on ? (
        <svg viewBox="0 0 12 12" width="10" height="10">
          <path d="M2.5 6.4 5 8.8 9.6 3.4" fill="none" stroke="#fff" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
        </svg>
      ) : null}
    </span>
  );
}

const openLink = (url: string) => {
  void openUrl(url).catch(() => window.open(url, "_blank"));
};

// —— Checklists (to-do, shopping) ——

interface Item {
  id: string;
  text: string;
  done: boolean;
}

const items = (...list: [string, boolean][]): Item[] => list.map(([text, done], i) => ({ id: `s${i}`, text, done }));

function makeChecklist(cfg: { key: string; title: string; icon: string; accent: string; placeholder: string; empty: string; sample: Item[] }) {
  return function Checklist(p: LibProps) {
    const [list, setList] = useLocal<Item[]>(p, cfg.key, [], cfg.sample);
    const style = pick(p.style, ["list", "card", "receipt"]);
    const done = list.filter((i) => i.done).length;
    const left = list.length - done;
    const ordered = [...list.filter((i) => !i.done), ...list.filter((i) => i.done)];
    const toggle = (id: string) => setList((l) => l.map((i) => (i.id === id ? { ...i, done: !i.done } : i)));
    const remove = (id: string) => setList((l) => l.filter((i) => i.id !== id));
    const clearDone = () => setList((l) => l.filter((i) => !i.done));
    return (
      <Panel
        title={style === "receipt" ? undefined : cfg.title}
        icon={cfg.icon}
        right={list.length ? `${done}/${list.length}` : undefined}
        className={cls("pw", `pw-check-list pw-check-list--${style}`, p.edit && "pw-edit")}
      >
        {style === "receipt" ? (
          <div className="pw-receipt__head">
            <span>{cfg.icon} {cfg.title}</span>
            <span>{left} to get</span>
          </div>
        ) : null}
        {style === "card" ? (
          <div className="pw-hero">
            <Ring value={list.length ? done / list.length : 0} size={40} stroke={5} color={cfg.accent}>
              <span className="pw-ring-small">{list.length ? Math.round((done / list.length) * 100) : 0}%</span>
            </Ring>
            <div className="lw-grow">
              <div className="pw-hero__big">{left === 0 && list.length ? "All done" : `${left} left`}</div>
              <div className="lw-sub">{done} completed</div>
            </div>
            {done > 0 ? (
              <Btn edit={p.edit} onPress={clearDone} className="pw-pill" title="Clear completed">
                Clear
              </Btn>
            ) : null}
          </div>
        ) : null}
        <div className="lw-list pw-items">
          {ordered.map((i) => (
            <div key={i.id} className={cls("pw-item", i.done && "is-done")}>
              <Btn edit={p.edit} onPress={() => toggle(i.id)} className="pw-item__check" title={i.done ? "Mark not done" : "Mark done"}>
                <Check on={i.done} color={cfg.accent} />
              </Btn>
              <span className="pw-item__text">{i.text}</span>
              <Btn edit={p.edit} onPress={() => remove(i.id)} className="pw-x" title="Remove">
                ×
              </Btn>
            </div>
          ))}
          {list.length === 0 ? <div className="pw-empty">{cfg.empty}</div> : null}
        </div>
        <AddInput edit={p.edit} placeholder={cfg.placeholder} onAdd={(text) => setList((l) => [...l, { id: uid(), text, done: false }])} />
      </Panel>
    );
  };
}

const TodoList = makeChecklist({
  key: "todos",
  title: "To-do",
  icon: "✅",
  accent: TINT.blue,
  placeholder: "Add a to-do…",
  empty: "Nothing to do. Enjoy it.",
  sample: items(["Reply to Sam", false], ["Book dentist", false], ["Review pull request", true], ["Plan weekend trip", false], ["Water the plants", true]),
});

const ShoppingList = makeChecklist({
  key: "shopping",
  title: "Shopping",
  icon: "🛒",
  accent: TINT.orange,
  placeholder: "Add an item…",
  empty: "The list is empty.",
  sample: items(["Oat milk", false], ["Avocados ×3", false], ["Sourdough", true], ["Coffee beans", false], ["Lemons", false], ["Pasta", true]),
});

// —— Calendar events ——

function sampleEvents(): EventItem[] {
  const t = new Date();
  const mk = (id: number, type: string, title: string, d: Date, time?: string): EventItem => ({
    id,
    event_type: type,
    title,
    occurs_on: time ? `${dayKey(d)}T${time}` : dayKey(d),
    annual: false,
    notify_minutes_before: 15,
    done: false,
    last_notified_on: null,
    created_at: "",
  });
  return [
    mk(1, "event", "Team stand-up", t, "10:00"),
    mk(2, "event", "Lunch with Mia", t, "13:00"),
    mk(3, "reminder", "Send invoice", t, "17:30"),
    mk(4, "birthday", "Alex's birthday", addDays(t, 1)),
    mk(5, "event", "Design review", addDays(t, 2), "15:00"),
    mk(6, "event", "Yoga class", addDays(t, 4), "18:30"),
  ];
}

function useEvents(preview: boolean) {
  const [list, setList] = useState<EventItem[]>(() => (preview ? sampleEvents() : []));
  useEffect(() => {
    if (preview) return;
    let alive = true;
    const load = () =>
      api
        .listEvents()
        .then((l) => alive && setList(l))
        .catch(() => undefined);
    void load();
    const t = window.setInterval(load, 5 * 60_000);
    return () => {
      alive = false;
      window.clearInterval(t);
    };
  }, [preview]);
  return list;
}

const hasTime = (ev: EventItem) => ev.occurs_on.length > 10;

/** When an event next happens (annual ones roll over to this or next year). */
function occurrence(ev: EventItem, now: Date): Date | null {
  const raw = ev.occurs_on.trim().replace(" ", "T");
  const d = new Date(raw.length <= 10 ? `${raw}T00:00` : raw);
  if (Number.isNaN(d.getTime())) return null;
  if (ev.annual) {
    d.setFullYear(now.getFullYear());
    if (d < startOfDay(now)) d.setFullYear(now.getFullYear() + 1);
  }
  return d;
}

const evIcon = (ev: EventItem) => (ev.event_type === "birthday" ? "🎂" : ev.event_type === "reminder" ? "🔔" : "📅");
const evColor = (ev: EventItem) => (ev.event_type === "birthday" ? TINT.pink : ev.event_type === "reminder" ? TINT.orange : TINT.blue);
const fmtTime = (d: Date) => d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });

function upcoming(list: EventItem[], now: Date, days: number) {
  const from = startOfDay(now);
  const to = addDays(from, days);
  return list
    .filter((e) => !e.done)
    .map((e) => ({ ev: e, at: occurrence(e, now) }))
    .filter((x): x is { ev: EventItem; at: Date } => x.at != null && x.at >= from && x.at < to)
    .sort((a, b) => a.at.getTime() - b.at.getTime());
}

function Agenda(p: LibProps) {
  const now = p.data.clock;
  const events = useEvents(p.preview);
  const style = pick(p.style, ["list", "timeline"]);
  const span = p.size === "large" || p.size === "xlarge" ? 7 : 3;
  const list = upcoming(events, now, span);
  const todayKey = dayKey(now);
  const groups: { key: string; label: string; rows: typeof list }[] = [];
  for (const x of list) {
    const k = dayKey(x.at);
    let g = groups.find((y) => y.key === k);
    if (!g) {
      const label = k === todayKey ? "Today" : k === dayKey(addDays(now, 1)) ? "Tomorrow" : x.at.toLocaleDateString([], { weekday: "long", day: "numeric", month: "short" });
      g = { key: k, label, rows: [] };
      groups.push(g);
    }
    g.rows.push(x);
  }
  return (
    <div className={cls("lw pw pw-agenda", `pw-agenda--${style}`)}>
      <div className="pw-agenda__date">
        <span className="pw-agenda__dow">{now.toLocaleDateString([], { weekday: "long" })}</span>
        <span className="pw-agenda__day">{now.getDate()}</span>
        <span className="lw-sub pw-agenda__month">{now.toLocaleDateString([], { month: "long" })}</span>
      </div>
      <div className="lw-list pw-agenda__list">
        {groups.length === 0 ? <div className="pw-empty">No events in the next {span} days</div> : null}
        {groups.map((g) => (
          <div key={g.key} className="pw-agenda__group">
            <div className="pw-agenda__label">{g.label}</div>
            {g.rows.map(({ ev, at }) => (
              <div key={`${ev.id}-${g.key}`} className="pw-agenda__ev" style={{ "--ev": evColor(ev) } as CSSProperties}>
                <span className="pw-agenda__bar" />
                <span className="lw-grow">
                  <span className="pw-agenda__title">{ev.title}</span>
                  <span className="pw-agenda__when">{hasTime(ev) ? fmtTime(at) : ev.event_type === "birthday" ? "Birthday" : "All day"}</span>
                </span>
                <span className="pw-agenda__icon">{evIcon(ev)}</span>
              </div>
            ))}
          </div>
        ))}
      </div>
    </div>
  );
}

function fmtUntil(ms: number) {
  if (ms <= 0) return "Now";
  const d = Math.floor(ms / 86_400_000);
  if (d >= 1) return `${d}d ${Math.floor((ms % 86_400_000) / 3_600_000)}h`;
  return fmtDuration(ms);
}

function Countdown(p: LibProps) {
  const now = p.data.clock;
  const events = useEvents(p.preview);
  const style = pick(p.style, ["ring", "big"]);
  const customTitle = String(p.options.title ?? "").trim();
  const customDate = String(p.options.date ?? "").trim();
  let title = "";
  let at: Date | null = null;
  let icon = "⏳";
  if (customDate) {
    const d = new Date(customDate.length <= 10 ? `${customDate}T00:00` : customDate);
    if (!Number.isNaN(d.getTime())) {
      at = d;
      title = customTitle || "Countdown";
    }
  } else if (p.preview) {
    at = addDays(startOfDay(now), 12);
    title = "Summer holiday";
    icon = "🏖️";
  } else {
    const next = upcoming(events, now, 366).find((x) => x.at.getTime() > now.getTime() || !hasTime(x.ev));
    if (next) {
      at = next.at;
      title = next.ev.title;
      icon = evIcon(next.ev);
    }
  }
  const ms = at ? at.getTime() - now.getTime() : 0;
  const days = Math.max(0, Math.ceil((startOfDay(at ?? now).getTime() - startOfDay(now).getTime()) / 86_400_000));
  const frac = at ? (days >= 1 ? 1 - Math.min(days, 30) / 30 : 1 - Math.max(0, ms) / 86_400_000) : 0;
  return (
    <div className={cls("lw pw pw-count", `pw-count--${style}`)}>
      {at ? (
        style === "ring" ? (
          <div className="pw-count__ring">
            <Ring value={frac} size={74} stroke={7} color={TINT.purple}>
              <span className="pw-count__num">{days >= 1 ? days : fmtUntil(ms).split(" ")[0]}</span>
              <span className="pw-count__unit">{days >= 1 ? (days === 1 ? "day" : "days") : "left"}</span>
            </Ring>
            <div className="pw-count__meta">
              <div className="pw-count__title">{icon} {title}</div>
              <div className="lw-sub">{at.toLocaleDateString([], { weekday: "short", day: "numeric", month: "short" })}</div>
              <div className="lw-sub pw-count__exact">{fmtUntil(ms)}</div>
            </div>
          </div>
        ) : (
          <div className="pw-count__bigwrap">
            <div className="lw-sub pw-count__label">{icon} {title}</div>
            <div className="pw-count__big">{days >= 1 ? days : fmtUntil(ms)}</div>
            <div className="lw-sub">{days >= 1 ? `${days === 1 ? "day" : "days"} to go · ${at.toLocaleDateString([], { day: "numeric", month: "short" })}` : "today"}</div>
          </div>
        )
      ) : (
        <div className="pw-empty lw-center">No upcoming events. Set a date in edit mode.</div>
      )}
      {p.edit ? (
        <div className="pw-fields">
          <Field label="Title" value={customTitle} placeholder="e.g. Holiday" onChange={(v) => p.setOptions({ title: v })} />
          <Field label="Date" type="date" value={customDate} onChange={(v) => p.setOptions({ date: v })} />
        </div>
      ) : null}
    </div>
  );
}

// —— Sticky note ——

const PAPER: Record<string, { bg: string; edge: string; ink: string }> = {
  yellow: { bg: "#fde68a", edge: "#f5d565", ink: "#3d3214" },
  pink: { bg: "#fbcfe8", edge: "#f5b3d7", ink: "#4a1d35" },
  blue: { bg: "#bfdbfe", edge: "#a3c8fb", ink: "#16304f" },
  green: { bg: "#bbf7d0", edge: "#9eeebb", ink: "#123d24" },
};

function Sticky(p: LibProps) {
  const color = pick(p.style, Object.keys(PAPER));
  const paper = PAPER[color];
  const [text, setText] = useLocal(p, "sticky", "", "Call mum 📞\nPick up parcel before 6\n\nIdea: weekend hike up the ridge — check the weather first!");
  return (
    <div className="lw pw pw-sticky" style={{ "--paper": paper.bg, "--edge": paper.edge, "--ink": paper.ink } as CSSProperties}>
      <textarea
        className="pw-sticky__text"
        value={text}
        placeholder="Write something…"
        spellCheck={false}
        readOnly={p.edit}
        tabIndex={p.edit ? -1 : 0}
        {...live(p.edit)}
        onClick={p.edit ? undefined : halt}
        onChange={(e) => setText(e.target.value)}
      />
      <span className="pw-sticky__fold" />
    </div>
  );
}

// —— App notes (synced with the app's notes) ——

function sampleNotes(): Note[] {
  const n = (id: number, title: string, body: string, pinned = false): Note => ({ id, title, body, pinned, checklist_json: "[]", updated_at: "", created_at: "" });
  return [
    n(1, "Ideas", "A widget that shows the sunrise as a gradient.\nDark mode for the dock.", true),
    n(2, "Meeting notes", "Ship v2 on Friday. Ana owns the release notes."),
    n(3, "Books", "Piranesi · The Overstory · Klara and the Sun"),
    n(4, "Recipes", "Lemon pasta: zest, butter, parmesan, pepper."),
  ];
}

function useNotes(preview: boolean) {
  const [notes, setNotes] = useState<Note[]>(() => (preview ? sampleNotes() : []));
  const [loaded, setLoaded] = useState(preview);
  const reload = () => {
    if (preview) return;
    api
      .listNotes()
      .then((l) => {
        setNotes(l);
        setLoaded(true);
      })
      .catch(() => setLoaded(true));
  };
  useEffect(() => {
    if (preview) return;
    reload();
    const t = window.setInterval(reload, 60_000);
    return () => window.clearInterval(t);
  }, [preview]);
  const sorted = [...notes].sort((a, b) => Number(b.pinned) - Number(a.pinned) || (b.updated_at || "").localeCompare(a.updated_at || ""));
  return { notes: sorted, setNotes, reload, loaded };
}

function NotesList(p: LibProps) {
  const { notes, setNotes, reload } = useNotes(p.preview);
  const [open, setOpen] = useState<number | null>(null);
  const add = (text: string) => {
    if (p.preview) {
      setNotes((l) => [{ id: Date.now(), title: text, body: "", pinned: false, checklist_json: "[]", updated_at: "9999", created_at: "" }, ...l]);
      return;
    }
    void api.upsertNote({ title: text, body: "", pinned: false, checklistJson: "[]" }).then(reload).catch(() => undefined);
  };
  const togglePin = (n: Note) => {
    if (p.preview) {
      setNotes((l) => l.map((x) => (x.id === n.id ? { ...x, pinned: !x.pinned } : x)));
      return;
    }
    void api.upsertNote({ id: n.id, title: n.title, body: n.body, pinned: !n.pinned, checklistJson: n.checklist_json }).then(reload).catch(() => undefined);
  };
  return (
    <Panel title="Notes" icon="🗒️" right={notes.length ? String(notes.length) : undefined} className={cls("pw pw-notes", p.edit && "pw-edit")}>
      <div className="lw-list pw-notes__list">
        {notes.length === 0 ? <div className="pw-empty">No notes yet</div> : null}
        {notes.map((n) => (
          <div key={n.id} className={cls("pw-note", open === n.id && "is-open")}>
            <Btn edit={p.edit} onPress={() => setOpen(open === n.id ? null : n.id)} className="pw-note__main">
              <span className="pw-note__title">{n.title || "Untitled"}</span>
              <span className="pw-note__body">{n.body || "No text"}</span>
            </Btn>
            <Btn edit={p.edit} onPress={() => togglePin(n)} className={cls("pw-note__pin", n.pinned && "is-on")} title={n.pinned ? "Unpin" : "Pin"}>
              📌
            </Btn>
          </div>
        ))}
      </div>
      <AddInput edit={p.edit} placeholder="New note title…" onAdd={add} />
    </Panel>
  );
}

function NoteEditor(p: LibProps) {
  const { notes, setNotes, loaded } = useNotes(p.preview);
  const [idx, setIdx] = useState(0);
  const note = notes.length ? notes[Math.min(idx, notes.length - 1)] : null;
  const [draft, setDraft] = useState<{ id: number | null; title: string; body: string } | null>(null);
  const timer = useRef<number | null>(null);
  const pending = useRef<(() => void) | null>(null);

  const shown = draft && (draft.id === (note?.id ?? null) || draft.id == null) ? draft : { id: note?.id ?? null, title: note?.title ?? "", body: note?.body ?? "" };

  const flush = () => {
    if (timer.current) window.clearTimeout(timer.current);
    timer.current = null;
    const f = pending.current;
    pending.current = null;
    f?.();
  };
  useEffect(() => () => flush(), []);

  const change = (patch: { title?: string; body?: string }) => {
    const next = { ...shown, ...patch };
    setDraft(next);
    if (p.preview) return;
    pending.current = () => {
      void api
        .upsertNote({ id: next.id, title: next.title || next.body.split("\n")[0].slice(0, 40) || "Note", body: next.body, pinned: note?.pinned ?? false, checklistJson: note?.checklist_json ?? "[]" })
        .then((saved) => {
          setNotes((l) => (l.some((x) => x.id === saved.id) ? l.map((x) => (x.id === saved.id ? saved : x)) : [saved, ...l]));
          setDraft((d) => (d && d.id == null ? { ...d, id: saved.id } : d));
        })
        .catch(() => undefined);
    };
    if (timer.current) window.clearTimeout(timer.current);
    timer.current = window.setTimeout(flush, 700);
  };
  const go = (d: number) => {
    flush();
    setDraft(null);
    setIdx((i) => (notes.length ? (i + d + notes.length) % notes.length : 0));
  };
  return (
    <Panel
      title="Note"
      icon="📝"
      className={cls("pw pw-editor", p.edit && "pw-edit")}
      right={
        notes.length > 1 ? (
          <span className="pw-editor__nav">
            <Btn edit={p.edit} onPress={() => go(-1)} title="Previous note">‹</Btn>
            <span>{Math.min(idx, notes.length - 1) + 1}/{notes.length}</span>
            <Btn edit={p.edit} onPress={() => go(1)} title="Next note">›</Btn>
          </span>
        ) : undefined
      }
    >
      <input
        className="pw-editor__title"
        value={shown.title}
        placeholder={loaded ? "Title" : "Loading…"}
        disabled={p.edit}
        {...live(p.edit)}
        onClick={halt}
        onChange={(e) => change({ title: e.target.value })}
      />
      <textarea
        className="pw-editor__body"
        value={shown.body}
        placeholder="Start typing — it saves to your notes."
        readOnly={p.edit}
        tabIndex={p.edit ? -1 : 0}
        {...live(p.edit)}
        onClick={p.edit ? undefined : halt}
        onBlur={flush}
        onChange={(e) => change({ body: e.target.value })}
      />
    </Panel>
  );
}

// —— Habits ——

const DEFAULT_HABITS = "💧 Water, 📚 Read, 🏃 Move, 🧘 Meditate";

function sampleHabitDays(names: string[], now: Date) {
  const out: Record<string, string[]> = {};
  names.forEach((n, hi) => {
    out[n] = Array.from({ length: 7 }, (_, i) => addDays(now, -i))
      .filter((_, i) => (i * 3 + hi * 5) % 7 < 5 - (hi % 2))
      .map(dayKey);
  });
  return out;
}

function Habits(p: LibProps) {
  const now = p.data.clock;
  const style = pick(p.style, ["grid", "rings"]);
  const raw = String(p.options.habits ?? DEFAULT_HABITS);
  const names = raw.split(",").map((s) => s.trim()).filter(Boolean).slice(0, 8);
  const [done, setDone] = useLocal<Record<string, string[]>>(p, "habits", {}, sampleHabitDays(names, now));
  const week = Array.from({ length: 7 }, (_, i) => addDays(now, i - 6));
  const today = dayKey(now);
  const toggle = (name: string, key: string) =>
    setDone((m) => {
      const cur = m[name] ?? [];
      return { ...m, [name]: cur.includes(key) ? cur.filter((k) => k !== key) : [...cur, key].slice(-120) };
    });
  const split = (n: string) => {
    const m = n.match(/^(\p{Extended_Pictographic}️?)\s*(.*)$/u);
    return m ? { emoji: m[1], label: m[2] || m[1] } : { emoji: n.slice(0, 1).toUpperCase(), label: n };
  };
  return (
    <Panel title="Habits" icon="🗓️" right={`${names.filter((n) => (done[n] ?? []).includes(today)).length}/${names.length} today`} className={cls("pw pw-habits", `pw-habits--${style}`, p.edit && "pw-edit")}>
      {style === "grid" ? (
        <div className="pw-habits__grid" style={{ "--rows": names.length } as CSSProperties}>
          <span />
          {week.map((d) => (
            <span key={dayKey(d)} className={cls("pw-habits__dow", dayKey(d) === today && "is-today")}>
              {d.toLocaleDateString([], { weekday: "narrow" })}
            </span>
          ))}
          {names.map((n) => {
            const h = split(n);
            return [
              <span key={`${n}-name`} className="pw-habits__name" title={h.label}>
                <span className="pw-habits__emoji">{h.emoji}</span>
                <span className="pw-habits__label">{h.label}</span>
              </span>,
              ...week.map((d) => {
                const k = dayKey(d);
                const on = (done[n] ?? []).includes(k);
                return (
                  <Btn key={`${n}-${k}`} edit={p.edit} onPress={() => toggle(n, k)} className={cls("pw-habits__cell", on && "is-on", k === today && "is-today")} title={`${h.label} · ${d.toLocaleDateString()}`}>
                    {on ? "✓" : ""}
                  </Btn>
                );
              }),
            ];
          })}
        </div>
      ) : (
        <div className="pw-habits__rings">
          {names.map((n, i) => {
            const h = split(n);
            const count = week.filter((d) => (done[n] ?? []).includes(dayKey(d))).length;
            const on = (done[n] ?? []).includes(today);
            const color = [TINT.blue, TINT.green, TINT.orange, TINT.purple, TINT.pink, TINT.teal, TINT.yellow, TINT.red][i % 8];
            return (
              <Btn key={n} edit={p.edit} onPress={() => toggle(n, today)} className={cls("pw-habits__ringbtn", on && "is-on")} title={`${h.label}: ${count}/7 this week`}>
                <Ring value={count / 7} size={44} stroke={5} color={color}>
                  <span className="pw-habits__ringemoji">{on ? "✓" : h.emoji}</span>
                </Ring>
                <span className="pw-habits__ringlabel">{h.label}</span>
              </Btn>
            );
          })}
        </div>
      )}
      {p.edit ? <Field label="Habits (comma separated)" value={raw} onChange={(v) => p.setOptions({ habits: v })} /> : null}
    </Panel>
  );
}

// —— Goal progress ——

function Goal(p: LibProps) {
  const style = pick(p.style, ["ring", "bar"]);
  const title = String(p.options.title ?? "") || "Pages read";
  const target = num(p.options.target, 100);
  const step = num(p.options.step, 1);
  const unit = String(p.options.unit ?? "");
  const [count, setCount] = useLocal(p, "goal", 0, 68);
  const frac = count / target;
  const add = (d: number) => setCount((c) => Math.max(0, Math.round((c + d) * 100) / 100));
  const controls = (
    <div className="pw-stepper">
      <Btn edit={p.edit} onPress={() => add(-step)} className="pw-round" title="Less">−</Btn>
      <Btn edit={p.edit} onPress={() => add(step)} className="pw-round pw-round--accent" title="More">+</Btn>
    </div>
  );
  return (
    <Panel title={title} icon="🎯" right={frac >= 1 ? "Done 🎉" : `${Math.round(frac * 100)}%`} className={cls("pw pw-goal", `pw-goal--${style}`, p.edit && "pw-edit")}>
      {style === "ring" ? (
        <div className="pw-goal__ring">
          <Ring value={frac} size={78} stroke={8} color={frac >= 1 ? TINT.green : TINT.teal}>
            <span className="pw-goal__num">{count}</span>
            <span className="pw-goal__of">of {target}</span>
          </Ring>
          <div className="pw-goal__side">
            <div className="lw-sub">{frac >= 1 ? "Goal reached" : `${Math.max(0, Math.round((target - count) * 100) / 100)} ${unit || "to go"}${unit ? " to go" : ""}`}</div>
            {controls}
          </div>
        </div>
      ) : (
        <div className="pw-goal__barwrap">
          <div className="pw-goal__line">
            <span className="pw-goal__big">{count}</span>
            <span className="lw-sub">/ {target} {unit}</span>
          </div>
          <Bar value={frac} color={frac >= 1 ? TINT.green : TINT.teal} height={8} />
          <div className="lw-row">
            <span className="lw-sub lw-grow">{frac >= 1 ? "Goal reached" : `${Math.round(frac * 100)}% complete`}</span>
            {controls}
          </div>
        </div>
      )}
      {p.edit ? (
        <div className="pw-fields pw-fields--grid">
          <Field label="Goal" value={String(p.options.title ?? "")} placeholder="Pages read" onChange={(v) => p.setOptions({ title: v })} />
          <Field label="Target" type="number" value={String(p.options.target ?? "100")} onChange={(v) => p.setOptions({ target: v })} />
          <Field label="Step" type="number" value={String(p.options.step ?? "1")} onChange={(v) => p.setOptions({ step: v })} />
          <Field label="Unit" value={unit} placeholder="pages" onChange={(v) => p.setOptions({ unit: v })} />
        </div>
      ) : null}
    </Panel>
  );
}

// —— Water ——

function Water(p: LibProps) {
  const style = pick(p.style, ["glass", "drops"]);
  const goal = Math.min(16, num(p.options.goal, 8));
  const today = dayKey(p.data.clock);
  const [state, setState] = useLocal(p, "water", { day: today, count: 0 }, { day: today, count: 5 });
  const count = state.day === today ? state.count : 0;
  const set = (n: number) => setState({ day: today, count: Math.max(0, Math.min(goal * 2, n)) });
  const frac = Math.min(1, count / goal);
  return (
    <Panel title="Water" icon="💧" right={`${count}/${goal}`} className={cls("pw pw-water", `pw-water--${style}`, p.edit && "pw-edit")}>
      {style === "glass" ? (
        <div className="pw-water__glasswrap">
          <svg className="pw-water__glass" viewBox="0 0 60 80">
            <defs>
              <clipPath id={`pw-glass-${p.tileId}`}>
                <path d="M8 6 H52 L46 74 H14 Z" />
              </clipPath>
            </defs>
            <g clipPath={`url(#pw-glass-${p.tileId})`}>
              <rect x="0" y="0" width="60" height="80" fill="rgba(255,255,255,0.08)" />
              <rect x="0" y={6 + 68 * (1 - frac)} width="60" height="80" fill="#5aa9ff" opacity="0.85" style={{ transition: "y 0.6s ease" }} />
            </g>
            <path d="M8 6 H52 L46 74 H14 Z" fill="none" stroke="rgba(255,255,255,0.55)" strokeWidth="2" strokeLinejoin="round" />
          </svg>
          <div className="pw-water__side">
            <div className="pw-water__big">{count}<span className="lw-sub"> glasses</span></div>
            <div className="lw-sub">{count >= goal ? "Goal reached 🎉" : `${goal - count} to go`}</div>
            <div className="pw-stepper">
              <Btn edit={p.edit} onPress={() => set(count - 1)} className="pw-round" title="Remove a glass">−</Btn>
              <Btn edit={p.edit} onPress={() => set(count + 1)} className="pw-round pw-round--accent" title="Add a glass">+</Btn>
            </div>
          </div>
        </div>
      ) : (
        <div className="pw-water__drops">
          {Array.from({ length: goal }, (_, i) => (
            <Btn key={i} edit={p.edit} onPress={() => set(i + 1 === count ? i : i + 1)} className={cls("pw-water__drop", i < count && "is-on")} title={`${i + 1} glass${i ? "es" : ""}`}>
              <svg viewBox="0 0 20 26" width="100%" height="100%">
                <path d="M10 1.5 C10 1.5 2 11 2 16.5 A8 8 0 0 0 18 16.5 C18 11 10 1.5 10 1.5 Z" />
              </svg>
            </Btn>
          ))}
        </div>
      )}
      {p.edit ? <Field label="Glasses a day" type="number" value={String(p.options.goal ?? "8")} onChange={(v) => p.setOptions({ goal: v })} /> : null}
    </Panel>
  );
}

// —— Focus timer (pomodoro) ——

interface FocusState {
  mode: "focus" | "break";
  endAt: number | null;
  left: number;
  rounds: number;
}

function Focus(p: LibProps) {
  const style = pick(p.style, ["ring", "minimal"]);
  const focusMin = num(p.options.focus, 25);
  const breakMin = num(p.options.break, 5);
  const len = (m: FocusState["mode"]) => (m === "focus" ? focusMin : breakMin) * 60_000;
  const [st, setSt] = useLocal<FocusState>(p, "focus", { mode: "focus", endAt: null, left: len("focus"), rounds: 0 }, { mode: "focus", endAt: null, left: 17 * 60_000 + 42_000, rounds: 2 });
  const now = p.data.clock.getTime();
  const left = st.endAt ? Math.max(0, st.endAt - now) : st.left;
  const running = st.endAt != null;

  useEffect(() => {
    if (st.endAt && now >= st.endAt) {
      const next = st.mode === "focus" ? "break" : "focus";
      setSt({ mode: next, endAt: null, left: len(next), rounds: st.mode === "focus" ? st.rounds + 1 : st.rounds });
      try {
        if ("Notification" in window && Notification.permission === "granted") new Notification(st.mode === "focus" ? "Focus done — take a break" : "Break over — back to focus");
      } catch {
        /* no notifications */
      }
    }
  }, [now]);

  const toggle = () => setSt((s) => (s.endAt ? { ...s, endAt: null, left: Math.max(0, s.endAt - Date.now()) } : { ...s, endAt: Date.now() + s.left }));
  const reset = () => setSt((s) => ({ ...s, endAt: null, left: len(s.mode) }));
  const skip = () => setSt((s) => {
    const next = s.mode === "focus" ? "break" : "focus";
    return { mode: next, endAt: null, left: len(next), rounds: s.mode === "focus" ? s.rounds + 1 : s.rounds };
  });
  const frac = 1 - left / len(st.mode);
  const mm = `${pad2(Math.floor(left / 60_000))}:${pad2(Math.floor((left % 60_000) / 1000))}`;
  const color = st.mode === "focus" ? TINT.red : TINT.green;
  const controls = (
    <div className="pw-focus__ctl">
      <Btn edit={p.edit} onPress={reset} className="pw-round" title="Reset">↺</Btn>
      <Btn edit={p.edit} onPress={toggle} className="pw-round pw-round--big" style={{ background: color }} title={running ? "Pause" : "Start"}>
        {running ? "❚❚" : "▶"}
      </Btn>
      <Btn edit={p.edit} onPress={skip} className="pw-round" title="Skip">⏭</Btn>
    </div>
  );
  return (
    <div className={cls("lw pw pw-focus", `pw-focus--${style}`, p.edit && "pw-edit")}>
      <div className="pw-focus__head">
        <span className="pw-focus__mode" style={{ color }}>{st.mode === "focus" ? "● Focus" : "● Break"}</span>
        <span className="pw-focus__dots">
          {Array.from({ length: 4 }, (_, i) => (
            <span key={i} className={cls(i < st.rounds % 4 || (st.rounds > 0 && st.rounds % 4 === 0) ? "is-on" : "")} />
          ))}
        </span>
      </div>
      {style === "ring" ? (
        <div className="pw-focus__main">
          <div className="pw-focus__ringbox">
            <Ring value={frac} size={96} stroke={7} color={color}>
              <span className="pw-focus__time">{mm}</span>
            </Ring>
          </div>
          {controls}
        </div>
      ) : (
        <div className="pw-focus__main pw-focus__main--min">
          <span className="pw-focus__bigtime">{mm}</span>
          <Bar value={frac} color={color} height={4} />
          {controls}
        </div>
      )}
      {p.edit ? (
        <div className="pw-fields pw-fields--grid">
          <Field label="Focus (min)" type="number" value={String(p.options.focus ?? "25")} onChange={(v) => p.setOptions({ focus: v })} />
          <Field label="Break (min)" type="number" value={String(p.options.break ?? "5")} onChange={(v) => p.setOptions({ break: v })} />
        </div>
      ) : null}
    </div>
  );
}

// —— One thing today ——

function OneThing(p: LibProps) {
  const style = pick(p.style, ["glass", "bold"]);
  const today = dayKey(p.data.clock);
  const [st, setSt] = useLocal(p, "one", { day: "", text: "", done: false }, { day: today, text: "Finish the quarterly report", done: false });
  const active = st.day === today && st.text;
  return (
    <div className={cls("lw pw pw-one", `pw-one--${style}`, p.edit && "pw-edit", active && st.done && "is-done")}>
      <div className="pw-one__label">⭐ Today's one thing</div>
      {active ? (
        <>
          <div className="pw-one__text">{st.text}</div>
          <div className="pw-one__row">
            <Btn edit={p.edit} onPress={() => setSt({ ...st, done: !st.done })} className="pw-pill pw-pill--strong">
              {st.done ? "✓ Done" : "Mark done"}
            </Btn>
            <Btn edit={p.edit} onPress={() => setSt({ day: "", text: "", done: false })} className="pw-pill" title="Change">
              Change
            </Btn>
          </div>
        </>
      ) : (
        <>
          <div className="pw-one__prompt">What matters most today?</div>
          <AddInput edit={p.edit} placeholder="Type it and press Enter" onAdd={(text) => setSt({ day: today, text, done: false })} />
        </>
      )}
    </div>
  );
}

// —— Streak ——

function streakOf(days: string[], now: Date) {
  const set = new Set(days);
  let d = set.has(dayKey(now)) ? now : addDays(now, -1);
  let n = 0;
  while (set.has(dayKey(d))) {
    n++;
    d = addDays(d, -1);
  }
  return n;
}

function Streak(p: LibProps) {
  const now = p.data.clock;
  const style = pick(p.style, ["flame", "calendar"]);
  const title = String(p.options.title ?? "") || "Workout";
  const sample = Array.from({ length: 40 }, (_, i) => addDays(now, -i)).filter((_, i) => i < 12 || (i % 3 !== 0 && i > 13)).map(dayKey);
  const [days, setDays] = useLocal<string[]>(p, "streak", [], sample);
  const today = dayKey(now);
  const doneToday = days.includes(today);
  const streak = streakOf(days, now);
  const best = (() => {
    const sorted = [...new Set(days)].sort();
    let b = 0;
    let run = 0;
    let prev: string | null = null;
    for (const k of sorted) {
      run = prev && dayKey(addDays(new Date(`${prev}T00:00`), 1)) === k ? run + 1 : 1;
      b = Math.max(b, run);
      prev = k;
    }
    return b;
  })();
  const toggle = () => setDays((l) => (l.includes(today) ? l.filter((k) => k !== today) : [...l, today].slice(-400)));
  const weeks = 5;
  const start = addDays(startOfDay(now), -((now.getDay() + 6) % 7) - (weeks - 1) * 7);
  return (
    <div className={cls("lw pw pw-streak", `pw-streak--${style}`, p.edit && "pw-edit")}>
      <div className="lw-head">
        <span className="lw-head__icon">🔥</span>
        <span className="lw-head__title">{title}</span>
        <span className="lw-head__right">Best {best}</span>
      </div>
      {style === "flame" ? (
        <div className="pw-streak__main">
          <span className={cls("pw-streak__flame", streak > 0 && "is-lit")}>🔥</span>
          <span className="pw-streak__num">{streak}</span>
          <span className="lw-sub">day streak</span>
        </div>
      ) : (
        <div className="pw-streak__cal">
          {Array.from({ length: weeks * 7 }, (_, i) => {
            const d = addDays(start, i);
            const k = dayKey(d);
            const future = d > now && k !== today;
            return <span key={k} className={cls("pw-streak__day", days.includes(k) && "is-on", k === today && "is-today", future && "is-future")} title={d.toLocaleDateString()} />;
          })}
        </div>
      )}
      <Btn edit={p.edit} onPress={toggle} className={cls("pw-pill pw-streak__btn", doneToday && "is-on")}>
        {doneToday ? "✓ Done today" : `Check in · ${streak} day${streak === 1 ? "" : "s"}`}
      </Btn>
      {p.edit ? <Field label="What are you tracking?" value={String(p.options.title ?? "")} placeholder="Workout" onChange={(v) => p.setOptions({ title: v })} /> : null}
    </div>
  );
}

// —— Mail ——

function sampleMail(): MailMessage[] {
  const m = (i: number, from: string, subject: string, preview: string, unread: boolean, minsAgo: number): MailMessage => ({
    id: `s${i}`,
    provider: "sample",
    subject,
    from,
    preview,
    received_at: new Date(Date.now() - minsAgo * 60_000).toISOString(),
    is_unread: unread,
    web_link: null,
  });
  return [
    m(1, "Ana Silva", "Release notes draft", "Here's the first pass — let me know what you think about…", true, 12),
    m(2, "GitHub", "[lucent] PR #214 merged", "Your pull request was merged into main.", true, 48),
    m(3, "Mia", "Lunch tomorrow?", "There's a new ramen place near the office.", true, 95),
    m(4, "Calendar", "Design review moved", "The design review is now on Thursday at 3 PM.", false, 180),
  ];
}

const ago = (iso: string, now: Date) => {
  const t = new Date(iso).getTime();
  if (Number.isNaN(t)) return "";
  const m = Math.max(0, Math.round((now.getTime() - t) / 60_000));
  if (m < 60) return `${m}m`;
  if (m < 60 * 24) return `${Math.round(m / 60)}h`;
  return new Date(t).toLocaleDateString([], { day: "numeric", month: "short" });
};

function Mail(p: LibProps) {
  const style = pick(p.style, ["count", "latest"]);
  const inbox = p.preview ? sampleMail() : p.data.mailInbox;
  const unread = p.preview ? 3 : p.data.unread;
  const top = inbox[0];
  const open = (m?: MailMessage) => {
    if (m?.web_link) openLink(m.web_link);
  };
  if (style === "count") {
    return (
      <div className={cls("lw pw pw-mail pw-mail--count", p.edit && "pw-edit")}>
        <div className="lw-head">
          <span className="lw-head__icon">✉️</span>
          <span className="lw-head__title">Mail</span>
        </div>
        <div className="pw-mail__count">
          <span className="pw-mail__num">{unread}</span>
          <span className="lw-sub">{unread === 1 ? "unread message" : "unread messages"}</span>
        </div>
        {top ? (
          <Btn edit={p.edit} onPress={() => open(top)} className="pw-mail__peek">
            <span className="pw-mail__from">{top.from}</span>
            <span className="pw-mail__subj">{top.subject}</span>
          </Btn>
        ) : (
          <div className="lw-sub">Inbox zero ✨</div>
        )}
      </div>
    );
  }
  const shown = inbox.slice(0, p.size === "small" ? 2 : p.size === "medium" ? 3 : 7);
  return (
    <Panel title="Inbox" icon="✉️" right={unread ? `${unread} unread` : undefined} className={cls("pw pw-mail pw-mail--latest", p.edit && "pw-edit")}>
      <div className="lw-list pw-mail__list">
        {shown.length === 0 ? <div className="pw-empty">No mail. Connect an account in Settings.</div> : null}
        {shown.map((m) => (
          <Btn key={m.id} edit={p.edit} onPress={() => open(m)} className={cls("pw-mail__row", m.is_unread && "is-unread")}>
            <span className="pw-mail__dot" />
            <span className="lw-grow pw-mail__txt">
              <span className="pw-mail__top">
                <span className="pw-mail__from">{m.from}</span>
                <span className="pw-mail__ago">{ago(m.received_at, p.data.clock)}</span>
              </span>
              <span className="pw-mail__subj">{m.subject}</span>
              <span className="pw-mail__prev">{m.preview}</span>
            </span>
          </Btn>
        ))}
      </div>
    </Panel>
  );
}

// —— Reading list / links ——

interface LinkItem {
  id: string;
  url: string;
  title: string;
  read: boolean;
}

const host = (url: string) => {
  try {
    return new URL(url).hostname.replace(/^www\./, "");
  } catch {
    return url;
  }
};

function parseLink(text: string): LinkItem | null {
  const m = text.match(/(https?:\/\/\S+|[\w-]+(\.[\w-]+)+\S*)/);
  if (!m) return null;
  const url = /^https?:/.test(m[1]) ? m[1] : `https://${m[1]}`;
  const title = text.replace(m[1], "").trim() || host(url);
  return { id: uid(), url, title, read: false };
}

const SAMPLE_LINKS: LinkItem[] = [
  { id: "a", url: "https://developer.mozilla.org", title: "CSS container queries guide", read: false },
  { id: "b", url: "https://tauri.app", title: "Tauri 2 release notes", read: false },
  { id: "c", url: "https://www.nytimes.com", title: "The weekend long read", read: true },
  { id: "d", url: "https://github.com", title: "Trending repositories", read: false },
];

const hueOf = (s: string) => [...s].reduce((h, c) => (h * 31 + c.charCodeAt(0)) % 360, 7);

function Links(p: LibProps) {
  const style = pick(p.style, ["list", "tiles"]);
  const [list, setList] = useLocal<LinkItem[]>(p, "links", [], SAMPLE_LINKS);
  const unread = list.filter((l) => !l.read).length;
  const open = (l: LinkItem) => {
    if (p.preview) return;
    openLink(l.url);
    setList((x) => x.map((y) => (y.id === l.id ? { ...y, read: true } : y)));
  };
  const remove = (id: string) => setList((x) => x.filter((y) => y.id !== id));
  const toggle = (id: string) => setList((x) => x.map((y) => (y.id === id ? { ...y, read: !y.read } : y)));
  const ordered = [...list.filter((l) => !l.read), ...list.filter((l) => l.read)];
  return (
    <Panel title="Reading list" icon="🔖" right={list.length ? `${unread} unread` : undefined} className={cls("pw pw-links", `pw-links--${style}`, p.edit && "pw-edit")}>
      <div className={cls(style === "tiles" ? "pw-links__tiles" : "lw-list pw-links__list")}>
        {list.length === 0 ? <div className="pw-empty">Paste a link below to save it</div> : null}
        {ordered.map((l) => {
          const h = host(l.url);
          const badge = (
            <span className="pw-links__badge" style={{ background: `hsl(${hueOf(h)} 55% 45%)` }}>
              {h.slice(0, 1).toUpperCase()}
            </span>
          );
          return style === "tiles" ? (
            <Btn key={l.id} edit={p.edit} onPress={() => open(l)} className={cls("pw-links__tile", l.read && "is-read")} title={l.url}>
              {badge}
              <span className="pw-links__title">{l.title}</span>
              <span className="pw-links__host">{h}</span>
            </Btn>
          ) : (
            <div key={l.id} className={cls("pw-links__row", l.read && "is-read")}>
              <Btn edit={p.edit} onPress={() => open(l)} className="pw-links__main" title={l.url}>
                {badge}
                <span className="lw-grow pw-links__txt">
                  <span className="pw-links__title">{l.title}</span>
                  <span className="pw-links__host">{h}</span>
                </span>
              </Btn>
              <Btn edit={p.edit} onPress={() => toggle(l.id)} className="pw-x pw-x--soft" title={l.read ? "Mark unread" : "Mark read"}>
                {l.read ? "↩" : "✓"}
              </Btn>
              <Btn edit={p.edit} onPress={() => remove(l.id)} className="pw-x" title="Remove">×</Btn>
            </div>
          );
        })}
      </div>
      <AddInput
        edit={p.edit}
        placeholder="Paste a link (optional title)…"
        onAdd={(t) => {
          const l = parseLink(t);
          if (l) setList((x) => [l, ...x].slice(0, 60));
        }}
      />
    </Panel>
  );
}

// —— Mood ——

const MOODS = [
  { e: "😞", label: "Rough", c: "#8b9cf7" },
  { e: "😕", label: "Meh", c: "#7cc4f5" },
  { e: "😐", label: "Okay", c: "#9ca3af" },
  { e: "🙂", label: "Good", c: "#86efac" },
  { e: "😄", label: "Great", c: "#fcd34d" },
];

function Mood(p: LibProps) {
  const now = p.data.clock;
  const style = pick(p.style, ["today", "week"]);
  const today = dayKey(now);
  const sample: Record<string, number> = {};
  [3, 4, 2, 3, 1, 4, 3].forEach((m, i) => (sample[dayKey(addDays(now, -i))] = m));
  const [log, setLog] = useLocal<Record<string, number>>(p, "mood", {}, sample);
  const cur = log[today];
  const set = (i: number) => setLog((l) => ({ ...l, [today]: i }));
  const week = Array.from({ length: 7 }, (_, i) => addDays(now, i - 6));
  const picker = (
    <div className="pw-mood__pick">
      {MOODS.map((m, i) => (
        <Btn key={m.label} edit={p.edit} onPress={() => set(i)} className={cls("pw-mood__opt", cur === i && "is-on")} title={m.label}>
          {m.e}
        </Btn>
      ))}
    </div>
  );
  return (
    <Panel title="Mood" icon="🌈" right={cur != null ? MOODS[cur].label : "Not logged"} className={cls("pw pw-mood", `pw-mood--${style}`, p.edit && "pw-edit")}>
      {style === "today" ? (
        <div className="pw-mood__today">
          <div className="pw-mood__big">{cur != null ? MOODS[cur].e : "🫥"}</div>
          <div className="lw-sub pw-mood__q">{cur != null ? "Logged for today" : "How are you feeling?"}</div>
          {picker}
        </div>
      ) : (
        <div className="pw-mood__weekwrap">
          <div className="pw-mood__week">
            {week.map((d) => {
              const k = dayKey(d);
              const m = log[k];
              return (
                <div key={k} className={cls("pw-mood__day", k === today && "is-today")}>
                  <span className="pw-mood__col">
                    <span style={{ height: m != null ? `${((m + 1) / 5) * 100}%` : "6%", background: m != null ? MOODS[m].c : "rgba(255,255,255,0.18)" }} />
                  </span>
                  <span className="pw-mood__face">{m != null ? MOODS[m].e : "·"}</span>
                  <span className="pw-mood__dow">{d.toLocaleDateString([], { weekday: "narrow" })}</span>
                </div>
              );
            })}
          </div>
          {picker}
        </div>
      )}
    </Panel>
  );
}

// —— Kanban ——

interface Card {
  id: string;
  text: string;
  col: 0 | 1 | 2;
}

const COLS = [
  { name: "To do", c: TINT.blue },
  { name: "Doing", c: TINT.orange },
  { name: "Done", c: TINT.green },
];

const SAMPLE_CARDS: Card[] = [
  { id: "1", text: "Write onboarding copy", col: 0 },
  { id: "2", text: "Fix dock flicker", col: 0 },
  { id: "3", text: "Widget gallery search", col: 1 },
  { id: "4", text: "Weather icons", col: 2 },
  { id: "5", text: "App icon export", col: 2 },
];

function Kanban(p: LibProps) {
  const [cards, setCards] = useLocal<Card[]>(p, "kanban", [], SAMPLE_CARDS);
  const move = (id: string, d: number) => setCards((l) => l.map((c) => (c.id === id ? { ...c, col: Math.max(0, Math.min(2, c.col + d)) as Card["col"] } : c)));
  const remove = (id: string) => setCards((l) => l.filter((c) => c.id !== id));
  return (
    <Panel title="Board" icon="📋" right={`${cards.filter((c) => c.col === 2).length}/${cards.length} done`} className={cls("pw pw-kanban", p.edit && "pw-edit")}>
      <div className="pw-kanban__cols">
        {COLS.map((col, ci) => {
          const list = cards.filter((c) => c.col === ci);
          return (
            <div key={col.name} className="pw-kanban__col" style={{ "--col": col.c } as CSSProperties}>
              <div className="pw-kanban__head">
                <span>{col.name}</span>
                <span className="pw-kanban__n">{list.length}</span>
              </div>
              <div className="lw-list pw-kanban__list">
                {list.map((c) => (
                  <div key={c.id} className="pw-kanban__card">
                    <span className="pw-kanban__text">{c.text}</span>
                    <span className="pw-kanban__acts">
                      {ci > 0 ? <Btn edit={p.edit} onPress={() => move(c.id, -1)} className="pw-mini" title="Move back">‹</Btn> : null}
                      {ci < 2 ? (
                        <Btn edit={p.edit} onPress={() => move(c.id, 1)} className="pw-mini" title="Move on">›</Btn>
                      ) : (
                        <Btn edit={p.edit} onPress={() => remove(c.id)} className="pw-mini" title="Remove">×</Btn>
                      )}
                    </span>
                  </div>
                ))}
              </div>
            </div>
          );
        })}
      </div>
      <AddInput edit={p.edit} placeholder="Add a card to To do…" onAdd={(text) => setCards((l) => [...l, { id: uid(), text, col: 0 }])} />
    </Panel>
  );
}

// —— Weekly planner ——

function Planner(p: LibProps) {
  const now = p.data.clock;
  const monday = addDays(startOfDay(now), -((now.getDay() + 6) % 7));
  const week = Array.from({ length: 7 }, (_, i) => addDays(monday, i));
  const today = dayKey(now);
  const sample: Record<string, Item[]> = {
    [dayKey(week[0])]: items(["Gym", true], ["Call bank", true]),
    [dayKey(week[1])]: items(["Dentist 9:30", true]),
    [dayKey(week[2])]: items(["Team lunch", false], ["Ship v2", false]),
    [dayKey(week[3])]: items(["Piano lesson", false]),
    [dayKey(week[4])]: items(["Date night", false]),
    [dayKey(week[5])]: items(["Farmers market", false], ["Hike", false]),
  };
  const [plan, setPlan] = useLocal<Record<string, Item[]>>(p, "planner", {}, sample);
  const [sel, setSel] = useState(today);
  const selKey = week.some((d) => dayKey(d) === sel) ? sel : today;
  const upd = (k: string, f: (l: Item[]) => Item[]) => setPlan((m) => ({ ...m, [k]: f(m[k] ?? []) }));
  const selItems = plan[selKey] ?? [];
  const selDate = week.find((d) => dayKey(d) === selKey) ?? now;
  return (
    <Panel title="This week" icon="🗓️" right={`${monday.toLocaleDateString([], { day: "numeric", month: "short" })} – ${week[6].toLocaleDateString([], { day: "numeric", month: "short" })}`} className={cls("pw pw-plan", p.edit && "pw-edit")}>
      <div className="pw-plan__days">
        {week.map((d) => {
          const k = dayKey(d);
          const l = plan[k] ?? [];
          return (
            <Btn key={k} edit={p.edit} onPress={() => setSel(k)} className={cls("pw-plan__day", k === selKey && "is-sel", k === today && "is-today", d < startOfDay(now) && "is-past")}>
              <span className="pw-plan__dow">{d.toLocaleDateString([], { weekday: "short" })}</span>
              <span className="pw-plan__num">{d.getDate()}</span>
              <span className="pw-plan__dots">
                {l.slice(0, 4).map((i) => (
                  <span key={i.id} className={i.done ? "is-done" : ""} />
                ))}
              </span>
            </Btn>
          );
        })}
      </div>
      <div className="pw-plan__detail">
        <div className="pw-plan__dlabel">{selKey === today ? "Today" : selDate.toLocaleDateString([], { weekday: "long", day: "numeric", month: "short" })}</div>
        <div className="lw-list pw-items">
          {selItems.length === 0 ? <div className="pw-empty">Nothing planned</div> : null}
          {selItems.map((i) => (
            <div key={i.id} className={cls("pw-item", i.done && "is-done")}>
              <Btn edit={p.edit} onPress={() => upd(selKey, (l) => l.map((x) => (x.id === i.id ? { ...x, done: !x.done } : x)))} className="pw-item__check">
                <Check on={i.done} color={TINT.purple} />
              </Btn>
              <span className="pw-item__text">{i.text}</span>
              <Btn edit={p.edit} onPress={() => upd(selKey, (l) => l.filter((x) => x.id !== i.id))} className="pw-x" title="Remove">×</Btn>
            </div>
          ))}
        </div>
        <AddInput edit={p.edit} placeholder="Add a plan…" onAdd={(text) => upd(selKey, (l) => [...l, { id: uid(), text, done: false }])} />
      </div>
    </Panel>
  );
}

/** Productivity widgets. */
export const WIDGETS: LibWidget[] = [
  {
    id: "productivity.todo",
    label: "To-do",
    blurb: "Check off, add and clear tasks",
    icon: "✅",
    category: "productivity",
    sizes: ["medium", "small", "large"],
    styles: [
      { id: "list", label: "List" },
      { id: "card", label: "Progress card" },
    ],
    Component: TodoList,
  },
  {
    id: "productivity.agenda",
    label: "Agenda",
    blurb: "Today's and upcoming events",
    icon: "📆",
    category: "productivity",
    sizes: ["medium", "small", "large"],
    styles: [
      { id: "list", label: "List" },
      { id: "timeline", label: "Timeline" },
    ],
    Component: Agenda,
  },
  {
    id: "productivity.countdown",
    label: "Countdown",
    blurb: "Days until your next event or a date",
    icon: "⏳",
    category: "productivity",
    sizes: ["small", "medium"],
    styles: [
      { id: "ring", label: "Ring" },
      { id: "big", label: "Big number" },
    ],
    Component: Countdown,
  },
  {
    id: "productivity.sticky",
    label: "Sticky note",
    blurb: "A paper note that saves as you type",
    icon: "🟨",
    category: "productivity",
    sizes: ["small", "medium", "large"],
    styles: [
      { id: "yellow", label: "Yellow" },
      { id: "pink", label: "Pink" },
      { id: "blue", label: "Blue" },
      { id: "green", label: "Green" },
    ],
    Component: Sticky,
  },
  {
    id: "productivity.notes",
    label: "Notes",
    blurb: "Your app notes, pinned first",
    icon: "🗒️",
    category: "productivity",
    sizes: ["medium", "large", "small"],
    Component: NotesList,
  },
  {
    id: "productivity.note-editor",
    label: "Quick note",
    blurb: "Edit your notes right on the desktop",
    icon: "📝",
    category: "productivity",
    sizes: ["medium", "large", "small"],
    Component: NoteEditor,
  },
  {
    id: "productivity.habits",
    label: "Habit tracker",
    blurb: "A week of check marks for each habit",
    icon: "🗓️",
    category: "productivity",
    sizes: ["medium", "large", "small"],
    styles: [
      { id: "grid", label: "Week grid" },
      { id: "rings", label: "Rings" },
    ],
    Component: Habits,
  },
  {
    id: "productivity.goal",
    label: "Goal",
    blurb: "Count your way to a target",
    icon: "🎯",
    category: "productivity",
    sizes: ["small", "medium"],
    styles: [
      { id: "ring", label: "Ring" },
      { id: "bar", label: "Bar" },
    ],
    Component: Goal,
  },
  {
    id: "productivity.water",
    label: "Water",
    blurb: "Glasses of water today",
    icon: "💧",
    category: "productivity",
    sizes: ["small", "medium"],
    styles: [
      { id: "glass", label: "Glass" },
      { id: "drops", label: "Drops" },
    ],
    Component: Water,
  },
  {
    id: "productivity.focus",
    label: "Focus timer",
    blurb: "25/5 pomodoro cycles",
    icon: "🍅",
    category: "productivity",
    sizes: ["small", "medium", "large"],
    styles: [
      { id: "ring", label: "Ring" },
      { id: "minimal", label: "Minimal" },
    ],
    Component: Focus,
  },
  {
    id: "productivity.one-thing",
    label: "One thing",
    blurb: "The single thing that matters today",
    icon: "⭐",
    category: "productivity",
    sizes: ["medium", "small"],
    styles: [
      { id: "glass", label: "Glass" },
      { id: "bold", label: "Bold" },
    ],
    Component: OneThing,
  },
  {
    id: "productivity.streak",
    label: "Streak",
    blurb: "Keep a daily chain going",
    icon: "🔥",
    category: "productivity",
    sizes: ["small", "medium"],
    styles: [
      { id: "flame", label: "Flame" },
      { id: "calendar", label: "Calendar" },
    ],
    Component: Streak,
  },
  {
    id: "productivity.mail",
    label: "Mail",
    blurb: "Unread count and latest messages",
    icon: "✉️",
    category: "productivity",
    sizes: ["small", "medium", "large"],
    styles: [
      { id: "count", label: "Unread" },
      { id: "latest", label: "Latest" },
    ],
    Component: Mail,
  },
  {
    id: "productivity.links",
    label: "Reading list",
    blurb: "Links to read later",
    icon: "🔖",
    category: "productivity",
    sizes: ["medium", "large", "small"],
    styles: [
      { id: "list", label: "List" },
      { id: "tiles", label: "Tiles" },
    ],
    Component: Links,
  },
  {
    id: "productivity.mood",
    label: "Mood",
    blurb: "Log how you feel each day",
    icon: "🌈",
    category: "productivity",
    sizes: ["small", "medium"],
    styles: [
      { id: "today", label: "Today" },
      { id: "week", label: "Week" },
    ],
    Component: Mood,
  },
  {
    id: "productivity.kanban",
    label: "Board",
    blurb: "A mini kanban: to do, doing, done",
    icon: "📋",
    category: "productivity",
    sizes: ["large", "medium"],
    Component: Kanban,
  },
  {
    id: "productivity.planner",
    label: "Week planner",
    blurb: "Plans for each day of this week",
    icon: "🗓️",
    category: "productivity",
    sizes: ["large", "medium"],
    Component: Planner,
  },
  {
    id: "productivity.shopping",
    label: "Shopping list",
    blurb: "Things to buy, ticked off as you go",
    icon: "🛒",
    category: "productivity",
    sizes: ["small", "medium", "large"],
    styles: [
      { id: "list", label: "List" },
      { id: "receipt", label: "Receipt" },
    ],
    Component: ShoppingList,
  },
];
