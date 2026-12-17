import { useCallback, useEffect, useMemo, useRef, useState, type KeyboardEvent, type ReactElement } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { api } from "@/lib/api";
import type { AppHit, TaskbarApp } from "@/lib/types";
import { calculate } from "@/shell/dock/bar/calc";
import type { PopId, TileToggle } from "@/shell/dock/bar/BarTile";
import { LockIcon, MoonIcon, PowerIcon, RestartIcon, SearchIcon, SparkleIcon } from "@/shell/icons";

type Result = {
  key: string;
  title: string;
  hint: string;
  icon?: string | null;
  Icon?: (props: { size?: number }) => ReactElement;
  /** Asks for a second Enter or click before running (restart, shut down). */
  confirm?: string;
  run: () => void;
};

const COMMANDS: { words: string[]; title: string; action: string; Icon: Result["Icon"]; confirm?: string }[] = [
  { words: ["lock", "verrouiller"], title: "Lock", action: "lock", Icon: LockIcon },
  { words: ["sleep", "veille"], title: "Sleep", action: "sleep", Icon: MoonIcon },
  { words: ["restart", "reboot", "redémarrer"], title: "Restart", action: "restart", Icon: RestartIcon, confirm: "Press again to restart" },
  { words: ["shut down", "shutdown", "power off", "éteindre"], title: "Shut down", action: "shutdown", Icon: PowerIcon, confirm: "Press again to shut down" },
  { words: ["sign out", "log out", "déconnexion"], title: "Sign out", action: "signout", Icon: PowerIcon, confirm: "Press again to sign out" },
];

const URL_RE = /^(https?:\/\/)?([\w-]+\.)+[a-z]{2,}(:\d+)?(\/\S*)?$/i;
const DEBOUNCE_MS = 70;

function shorten(text: string, max = 60) {
  return text.length > max ? `${text.slice(0, max - 1)}…` : text;
}

/** Search state shared by the field on the bar and the results above it. */
export function useBarSearch(apps: TaskbarApp[], onDone: () => void) {
  const [query, setQuery] = useState("");
  const [hits, setHits] = useState<AppHit[]>([]);
  const [selected, setSelected] = useState(0);
  const [armed, setArmed] = useState<string | null>(null);

  useEffect(() => {
    const q = query.trim();
    if (!q) {
      setHits([]);
      return;
    }
    let alive = true;
    const timer = window.setTimeout(() => {
      void api
        .searchApps(q)
        .then((next) => {
          if (alive) setHits(next);
        })
        .catch(() => undefined);
    }, DEBOUNCE_MS);
    return () => {
      alive = false;
      window.clearTimeout(timer);
    };
  }, [query]);

  useEffect(() => {
    setSelected(0);
    setArmed(null);
  }, [query]);

  const results = useMemo<Result[]>(() => {
    const q = query.trim();
    if (!q) return [];
    const lower = q.toLowerCase();
    const out: Result[] = [];

    const value = calculate(q);
    if (value != null) {
      out.push({
        key: "calc",
        title: `= ${value}`,
        hint: "Copy",
        Icon: SparkleIcon,
        run: () => void navigator.clipboard?.writeText(value),
      });
    }

    for (const hit of hits) {
      out.push({
        key: `app:${hit.path}`,
        title: hit.name,
        hint: "App",
        icon: hit.icon,
        run: () => void api.openDesktopItem(hit.path),
      });
    }

    for (const app of apps) {
      for (const win of app.windows) {
        if (!win.title.toLowerCase().includes(lower)) continue;
        out.push({
          key: `win:${win.hwnd}`,
          title: shorten(win.title),
          hint: "Window",
          icon: app.icon,
          run: () => void api.activateDockApp(win.hwnd, null),
        });
        if (out.length > 14) break;
      }
    }

    if (lower.length >= 2) {
      for (const cmd of COMMANDS) {
        if (!cmd.words.some((word) => word.startsWith(lower))) continue;
        out.push({
          key: `cmd:${cmd.action}`,
          title: cmd.title,
          hint: "System",
          Icon: cmd.Icon,
          confirm: cmd.confirm,
          run: () => void api.powerAction(cmd.action),
        });
      }
    }

    if (URL_RE.test(q) && !q.includes(" ")) {
      const url = /^https?:\/\//i.test(q) ? q : `https://${q}`;
      out.push({ key: "url", title: `Open ${shorten(q, 40)}`, hint: "Website", Icon: SearchIcon, run: () => void openUrl(url) });
    }

    out.push({
      key: "windows",
      title: `Search Windows for “${shorten(q, 32)}”`,
      hint: "Windows",
      Icon: SearchIcon,
      run: () => void api.openSystemSearch(q),
    });
    out.push({
      key: "web",
      title: `Search the web for “${shorten(q, 32)}”`,
      hint: "Web",
      Icon: SearchIcon,
      run: () => void openUrl(`https://www.bing.com/search?q=${encodeURIComponent(q)}`),
    });
    return out;
  }, [query, hits, apps]);

  const runResult = useCallback(
    (result: Result) => {
      if (result.confirm && armed !== result.key) {
        setArmed(result.key);
        return;
      }
      result.run();
      setQuery("");
      onDone();
    },
    [armed, onDone],
  );

  const onKeyDown = useCallback(
    (e: KeyboardEvent<HTMLInputElement>) => {
      if (e.key === "ArrowDown") {
        e.preventDefault();
        setSelected((i) => Math.min(i + 1, Math.max(0, results.length - 1)));
        setArmed(null);
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        setSelected((i) => Math.max(i - 1, 0));
        setArmed(null);
      } else if (e.key === "Enter") {
        e.preventDefault();
        const result = results[selected];
        if (result) runResult(result);
      } else if (e.key === "Escape") {
        e.preventDefault();
        setQuery("");
        onDone();
      }
    },
    [results, selected, runResult, onDone],
  );

  const reset = useCallback(() => {
    setQuery("");
    setArmed(null);
  }, []);

  return { query, setQuery, results, selected, setSelected, armed, runResult, onKeyDown, reset };
}

export type BarSearch = ReturnType<typeof useBarSearch>;

type TileProps = {
  search: BarSearch;
  open: boolean;
  onToggle: TileToggle;
  onOpen: (id: PopId, anchor: HTMLElement) => void;
};

/** The search field on the bar. Typing needs the shell to take keyboard focus first. */
export function SearchTile({ search, open, onOpen }: TileProps) {
  const tileRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);

  const engage = () => {
    const tile = tileRef.current;
    if (!tile) return;
    if (!open) onOpen("search", tile);
    void api
      .shellKeyboardFocus(true)
      .catch(() => undefined)
      .finally(() => inputRef.current?.focus());
  };

  useEffect(() => {
    if (!open) inputRef.current?.blur();
  }, [open]);

  return (
    <div
      ref={tileRef}
      className={`bar-tile bar-tile--search${open ? " is-open" : ""}`}
      data-bar-tile="search"
      onPointerDown={(e) => {
        if (e.button !== 0) return;
        e.preventDefault();
        engage();
      }}
    >
      <span className="bar-search__icon">
        <SearchIcon size={15} />
      </span>
      <input
        ref={inputRef}
        className="bar-search__input"
        value={search.query}
        placeholder="Search or open"
        spellCheck={false}
        autoComplete="off"
        aria-label="Search apps, windows and the web"
        onChange={(e) => search.setQuery(e.target.value)}
        onKeyDown={search.onKeyDown}
      />
    </div>
  );
}

export function SearchResults({ search }: { search: BarSearch }) {
  if (!search.query.trim()) {
    return (
      <p className="bar-search__empty">
        Type to find apps, open windows, a sum like 12*4, or search the web.
      </p>
    );
  }
  return (
    <ul className="bar-search__list" role="listbox" aria-label="Results">
      {search.results.map((result, index) => {
        const armed = search.armed === result.key;
        return (
          <li key={result.key} role="option" aria-selected={index === search.selected}>
            <button
              type="button"
              className={`bar-row${index === search.selected ? " is-selected" : ""}${armed ? " is-armed" : ""}`}
              onMouseEnter={() => search.setSelected(index)}
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => search.runResult(result)}
            >
              <span className="bar-row__icon">
                {result.icon ? (
                  <img src={result.icon} alt="" draggable={false} />
                ) : result.Icon ? (
                  <result.Icon size={16} />
                ) : null}
              </span>
              <span className="bar-row__title">{armed && result.confirm ? result.confirm : result.title}</span>
              <span className="bar-row__hint">{result.hint}</span>
            </button>
          </li>
        );
      })}
    </ul>
  );
}
