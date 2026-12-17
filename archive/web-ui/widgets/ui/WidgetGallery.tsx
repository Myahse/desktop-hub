import { useMemo, useState } from "react";
import type { PowerActionId, WidgetModuleKind, WidgetPlacement } from "@/widgets/types";
import {
  CATEGORY_LABELS,
  MODULE_CATALOG,
  type WidgetCategory,
} from "@/widgets/catalog/widgetCatalog";

export type GalleryPick = {
  placement: WidgetPlacement;
  module?: WidgetModuleKind | null;
  title?: string;
  powerActions?: PowerActionId[];
};

type Props = {
  onPick: (pick: GalleryPick) => void;
  onClose: () => void;
};

export function WidgetGallery({ onPick, onClose }: Props) {
  const [placement, setPlacement] = useState<WidgetPlacement>("sidebar");

  const categories = useMemo(() => {
    const set = new Set<WidgetCategory>();
    for (const w of MODULE_CATALOG) set.add(w.category);
    return [...set];
  }, []);

  return (
    <div className="wg-backdrop" onClick={onClose} role="presentation">
      <div
        className="wg-sheet"
        onClick={(e) => e.stopPropagation()}
        role="dialog"
        aria-label="Widget gallery"
      >
        <header className="wg-head">
          <div>
            <h2>Widget Gallery</h2>
            <p>Create a container, name it, and choose what goes inside. Sidebar widgets stay out of your apps; desktop widgets auto-hide while you work.</p>
          </div>
          <button type="button" className="wg-close" onClick={onClose} aria-label="Close">
            ×
          </button>
        </header>

        <div className="wg-placement">
          <span>Add to</span>
          <button
            type="button"
            className={`wg-pill${placement === "sidebar" ? " is-on" : ""}`}
            onClick={() => setPlacement("sidebar")}
          >
            Sidebar (recommended)
          </button>
          <button
            type="button"
            className={`wg-pill${placement === "desktop" ? " is-on" : ""}`}
            onClick={() => setPlacement("desktop")}
          >
            Desktop
          </button>
        </div>

        <button
          type="button"
          className="wg-new-container"
          onClick={() => {
            onPick({ placement, module: null, title: "New widget" });
            onClose();
          }}
        >
          <span className="wg-new-container__icon">+</span>
          <span>
            <strong>Blank container</strong>
            <em>Name it and pick content in edit mode</em>
          </span>
        </button>

        <div className="wg-scroll">
          {categories.map((cat) => (
            <section key={cat} className="wg-section">
              <h3>{CATEGORY_LABELS[cat]}</h3>
              <div className="wg-grid">
                {MODULE_CATALOG.filter((w) => w.category === cat).map((entry) => (
                  <button
                    key={entry.id ?? entry.kind}
                    type="button"
                    className="wg-card"
                    onClick={() => {
                      onPick({
                        placement,
                        module: entry.kind,
                        title: entry.label,
                        powerActions: entry.defaultPowerActions,
                      });
                      onClose();
                    }}
                  >
                    <span className="wg-card__icon">{entry.icon}</span>
                    <strong>{entry.label}</strong>
                    <em>{entry.blurb}</em>
                  </button>
                ))}
              </div>
            </section>
          ))}
        </div>
      </div>
    </div>
  );
}
