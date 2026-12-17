import { useCallback, useEffect, useState } from "react";
import { api } from "@/lib/api";
import type { ShelfItem } from "@/lib/types";
import { BarTile, type TileToggle } from "@/shell/dock/bar/BarTile";
import { CloseIcon, FolderIcon } from "@/shell/icons";

/** The File Shelf's contents, plus every action on it. */
export function useShelf() {
  const [items, setItems] = useState<ShelfItem[]>([]);
  const [error, setError] = useState<string | null>(null);

  const run = useCallback(async (fn: () => Promise<ShelfItem[]>) => {
    try {
      setItems(await fn());
      setError(null);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
      void api.shelfList().then(setItems).catch(() => undefined);
    }
  }, []);

  useEffect(() => {
    void api.shelfList().then(setItems).catch(() => undefined);
  }, []);

  return {
    items,
    error,
    clearError: () => setError(null),
    add: (paths: string[]) => run(() => api.shelfAdd(paths)),
    remove: (name: string) => run(() => api.shelfRemove(name)),
    clear: () => run(() => api.shelfClear()),
    rename: (name: string, to: string) => run(() => api.shelfRename(name, to)),
    paste: () => run(() => api.shelfPaste()),
    copy: async (paths: string[]) => {
      try {
        await api.shelfCopy(paths);
        setError(null);
        return true;
      } catch (e) {
        setError(e instanceof Error ? e.message : String(e));
        return false;
      }
    },
  };
}

export type Shelf = ReturnType<typeof useShelf>;

const iconCache = new Map<string, string | null>();

function useFileIcon(path: string) {
  const [icon, setIcon] = useState<string | null>(() => iconCache.get(path) ?? null);
  useEffect(() => {
    if (iconCache.has(path)) {
      setIcon(iconCache.get(path) ?? null);
      return;
    }
    let alive = true;
    void api
      .getDesktopIcon(path)
      .then((uri) => {
        iconCache.set(path, uri ?? null);
        if (alive) setIcon(uri ?? null);
      })
      .catch(() => iconCache.set(path, null));
    return () => {
      alive = false;
    };
  }, [path]);
  return icon;
}

function ShelfGlyph({ size = 16 }: { size?: number }) {
  return (
    <svg viewBox="0 0 24 24" width={size} height={size} fill="none" stroke="currentColor" strokeWidth={1.7} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d="M4 13.5V18a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-4.5" />
      <path d="M4 13.5 6.4 6.3A2 2 0 0 1 8.3 5h7.4a2 2 0 0 1 1.9 1.3L20 13.5h-4.3a1 1 0 0 0-.9.6l-.6 1.3a1 1 0 0 1-.9.6h-2.6a1 1 0 0 1-.9-.6l-.6-1.3a1 1 0 0 0-.9-.6Z" />
    </svg>
  );
}

export function ShelfChip({
  count,
  dropping,
  open,
  onToggle,
}: {
  count: number;
  dropping: boolean;
  open: boolean;
  onToggle: TileToggle;
}) {
  return (
    <BarTile
      id="shelf"
      open={open}
      onToggle={onToggle}
      label={`File Shelf, ${count} ${count === 1 ? "item" : "items"}`}
      className={dropping ? "is-dropping" : undefined}
    >
      <span className="bar-shelf__glyph">
        <ShelfGlyph />
      </span>
      <span className="bar-tile__text">
        <span className="bar-tile__title">{dropping ? "Drop to keep" : "File Shelf"}</span>
        <span className="bar-tile__sub">
          {dropping ? "Copies go on the shelf" : `${count} ${count === 1 ? "item" : "items"}`}
        </span>
      </span>
    </BarTile>
  );
}

function size(bytes: number) {
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KB", "MB", "GB"];
  let v = bytes / 1024;
  let i = 0;
  while (v >= 1024 && i < units.length - 1) {
    v /= 1024;
    i += 1;
  }
  return `${v.toFixed(v >= 10 ? 0 : 1)} ${units[i]}`;
}

function ShelfRow({ item, shelf }: { item: ShelfItem; shelf: Shelf }) {
  const icon = useFileIcon(item.path);
  const [menu, setMenu] = useState(false);
  const [renaming, setRenaming] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);

  const finishRename = async () => {
    const to = renaming?.trim();
    setRenaming(null);
    if (to && to !== item.name) await shelf.rename(item.name, to);
  };

  return (
    <li className={`bar-shelf__item${menu ? " is-open" : ""}`}>
      <div className="bar-shelf__row">
        {renaming != null ? (
          <div className="bar-shelf__open is-editing">
            <span className="bar-row__icon">
              {icon ? <img src={icon} alt="" draggable={false} /> : item.isDir ? <FolderIcon size={16} /> : <ShelfGlyph />}
            </span>
            <input
              className="bar-shelf__rename"
              value={renaming}
              autoFocus
              aria-label="New name"
              onChange={(e) => setRenaming(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter") void finishRename();
                if (e.key === "Escape") setRenaming(null);
              }}
              onBlur={() => void finishRename()}
            />
          </div>
        ) : (
          <button
            type="button"
            className="bar-shelf__open"
            title={`Open ${item.name}`}
            onClick={() => void api.openDesktopItem(item.path)}
          >
            <span className="bar-row__icon">
              {icon ? <img src={icon} alt="" draggable={false} /> : item.isDir ? <FolderIcon size={16} /> : <ShelfGlyph />}
            </span>
            <span className="bar-row__title">{item.name}</span>
            <span className="bar-row__hint">{size(item.size)}</span>
          </button>
        )}
        <button
          type="button"
          className="bar-shelf__more"
          aria-label={`More for ${item.name}`}
          aria-expanded={menu}
          onClick={() => setMenu((m) => !m)}
        >
          ···
        </button>
      </div>
      {menu ? (
        <div className="bar-shelf__actions">
          <button
            type="button"
            onClick={async () => {
              if (await shelf.copy([item.path])) {
                setCopied(true);
                window.setTimeout(() => setCopied(false), 1400);
              }
            }}
          >
            {copied ? "Copied" : "Copy"}
          </button>
          <button type="button" onClick={() => void api.shelfReveal(item.path)}>
            Show in folder
          </button>
          <button
            type="button"
            onClick={() => {
              setMenu(false);
              void api.shellKeyboardFocus(true).catch(() => undefined);
              setRenaming(item.name);
            }}
          >
            Rename
          </button>
          <button type="button" className="is-danger" onClick={() => void shelf.remove(item.name)}>
            Remove
          </button>
        </div>
      ) : null}
    </li>
  );
}

export function ShelfPanel({ shelf }: { shelf: Shelf }) {
  const [copiedAll, setCopiedAll] = useState(false);
  return (
    <div className="bar-shelf">
      <div className="bar-shelf__head">
        <p className="bar-shelf__title">File Shelf</p>
        <span className="bar-shelf__tools">
          <button type="button" className="bar-link" onClick={() => void shelf.paste()}>
            Paste
          </button>
          <button
            type="button"
            className="bar-link"
            disabled={!shelf.items.length}
            onClick={async () => {
              if (await shelf.copy(shelf.items.map((i) => i.path))) {
                setCopiedAll(true);
                window.setTimeout(() => setCopiedAll(false), 1400);
              }
            }}
          >
            {copiedAll ? "Copied" : "Copy all"}
          </button>
          <button
            type="button"
            className="bar-icon-btn"
            aria-label="Empty the shelf"
            title="Empty the shelf"
            disabled={!shelf.items.length}
            onClick={() => void shelf.clear()}
          >
            <CloseIcon size={12} />
          </button>
        </span>
      </div>
      {shelf.items.length ? (
        <ul className="bar-shelf__list">
          {shelf.items.map((item) => (
            <ShelfRow key={item.name} item={item} shelf={shelf} />
          ))}
        </ul>
      ) : (
        <p className="bar-pop__empty">Drop files on the bar to keep them here.</p>
      )}
      {shelf.error ? <p className="bar-shelf__error">{shelf.error}</p> : null}
      <p className="bar-pop__hint">
        These are copies of your files. Click one to open it; “···” copies it for pasting in File Explorer, renames or
        removes it.
      </p>
    </div>
  );
}
