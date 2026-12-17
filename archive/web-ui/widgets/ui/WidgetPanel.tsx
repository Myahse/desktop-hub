import type { DesktopTile, WidgetSize } from "@/widgets/types";
import type { useDesktopData } from "@/widgets/state/useDesktopData";
import { CONTAINER_SIZES, SIZE_LABELS } from "@/widgets/catalog/widgetCatalog";
import { renderWidget } from "@/widgets/ui/renderWidget";
import { SidebarActivitySection } from "@/widgets/ui/sidebar/SidebarActivitySection";
import { SidebarMailSection } from "@/widgets/ui/sidebar/SidebarMailSection";
import { tileSize } from "@/widgets/layout/layoutUtils";
import type { IslandActivity } from "@/shell/dynamic-island/activities/types";

type Props = {
  open: boolean;
  edit: boolean;
  tiles: DesktopTile[];
  selected: string | null;
  data: ReturnType<typeof useDesktopData>;
  activities: IslandActivity[];
  activeActivityId?: string | null;
  onClose: () => void;
  onSelect: (id: string) => void;
  onRemove: (id: string) => void;
  onResize: (id: string, size: WidgetSize) => void;
  onOpen: () => void;
};

export function WidgetPanel({
  open,
  edit,
  tiles,
  selected,
  data,
  activities,
  activeActivityId,
  onClose,
  onSelect,
  onRemove,
  onResize,
  onOpen,
}: Props) {
  return (
    <>
      <button
        type="button"
        className={`wp-edge${open ? " is-open" : ""}`}
        onClick={() => (open ? onClose() : onOpen())}
        aria-label={open ? "Close sidebar" : "Open widget sidebar"}
        title="Widget sidebar"
      />
      <aside className={`wp-panel${open ? " is-open" : ""}${edit ? " wp-panel--edit" : ""}`}>
        <header className="wp-head">
          <h2>Today</h2>
          <button type="button" className="wp-close" onClick={onClose} aria-label="Close">
            ×
          </button>
        </header>
        <div className="wp-stack">
          <section className="wp-section">
            <h3 className="wp-section__title">
              Mail
              {data.unread > 0 ? (
                <span className="wp-section__badge">{data.unread}</span>
              ) : null}
            </h3>
            <SidebarMailSection inbox={data.mailInbox} unread={data.unread} />
          </section>

          <section className="wp-section">
            <h3 className="wp-section__title">Activity</h3>
            <SidebarActivitySection activities={activities} activeId={activeActivityId} />
          </section>

          {tiles.length > 0 ? (
            <>
              <div className="wp-section-divider">
                <span>Widgets</span>
              </div>
              {tiles.map((tile) => (
                <article
                  key={tile.id}
                  className={`wp-widget${edit ? " wp-widget--jiggle" : ""}${selected === tile.id && edit ? " is-selected" : ""}`}
                  onClick={() => edit && onSelect(tile.id)}
                >
                  {edit ? (
                    <>
                      <button
                        type="button"
                        className="wp-remove"
                        onClick={(e) => {
                          e.stopPropagation();
                          onRemove(tile.id);
                        }}
                        aria-label="Remove widget"
                      >
                        −
                      </button>
                      <div className="wp-sizes">
                        {CONTAINER_SIZES.map((size) => (
                          <button
                            key={size}
                            type="button"
                            className={`wp-size${tileSize(tile) === size ? " is-on" : ""}`}
                            onClick={(e) => {
                              e.stopPropagation();
                              onResize(tile.id, size);
                            }}
                          >
                            {SIZE_LABELS[size]}
                          </button>
                        ))}
                      </div>
                    </>
                  ) : null}
                  <div className="wp-widget__body">{renderWidget(tile, data, { edit })}</div>
                </article>
              ))}
            </>
          ) : null}
        </div>
      </aside>
    </>
  );
}
