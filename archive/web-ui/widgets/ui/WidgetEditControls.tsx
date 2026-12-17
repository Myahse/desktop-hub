import type { DesktopTile, PowerActionId, StatsDisplayStyle, WidgetModuleKind, WidgetSize } from "@/widgets/types";
import { ALL_POWER_ACTIONS, POWER_ACTION_META, STATS_STYLE_LABELS } from "@/widgets/types";
import { CONTAINER_SIZES, MODULE_CATALOG, SIZE_LABELS } from "@/widgets/catalog/widgetCatalog";
import { tileSize } from "@/widgets/layout/layoutUtils";

type Props = {
  tile: DesktopTile;
  onResize: (size: WidgetSize) => void;
  onModuleChange: (module: WidgetModuleKind | null) => void;
  onConfigChange?: (patch: Partial<NonNullable<DesktopTile["config"]>>) => void;
  iconPicking: boolean;
  onIconPickingChange: (picking: boolean) => void;
};

const STATS_STYLES = Object.keys(STATS_STYLE_LABELS) as StatsDisplayStyle[];

export function WidgetEditControls({
  tile,
  onResize,
  onModuleChange,
  onConfigChange,
  iconPicking,
  onIconPickingChange,
}: Props) {
  const size = tileSize(tile);
  const activeModule = tile.config?.module ?? null;
  const iconCount = tile.config?.iconPaths?.length ?? 0;
  const statsStyle = tile.config?.statsStyle ?? "dial";
  const powerActions = tile.config?.powerActions ?? [];

  const togglePowerAction = (id: PowerActionId) => {
    const next = powerActions.includes(id)
      ? powerActions.filter((a) => a !== id)
      : [...powerActions, id];
    onConfigChange?.({ powerActions: next.length ? next : [id] });
  };

  return (
    <>
      <div className="desktop__modules">
        <button
          type="button"
          className={`desktop__module${activeModule === null ? " is-on" : ""}`}
          title="Empty"
          onClick={(e) => {
            e.stopPropagation();
            onIconPickingChange(false);
            onModuleChange(null);
          }}
        >
          ∅
        </button>
        {MODULE_CATALOG.map((entry) => (
          <button
            key={entry.kind}
            type="button"
            className={`desktop__module${activeModule === entry.kind ? " is-on" : ""}`}
            title={entry.label}
            onClick={(e) => {
              e.stopPropagation();
              if (entry.kind !== "icons") onIconPickingChange(false);
              onModuleChange(entry.kind);
            }}
          >
            {entry.icon}
          </button>
        ))}
      </div>
      {activeModule === "icons" ? (
        <button
          type="button"
          className={`desktop__pick-icons${iconPicking ? " is-on" : ""}`}
          onClick={(e) => {
            e.stopPropagation();
            onIconPickingChange(!iconPicking);
          }}
        >
          {iconPicking ? "Done picking" : iconCount > 0 ? `Pick icons (${iconCount})` : "Pick icons"}
        </button>
      ) : null}
      {activeModule === "stats" ? (
        <div className="desktop__stats-styles">
          {STATS_STYLES.map((s) => (
            <button
              key={s}
              type="button"
              className={`desktop__stats-style${statsStyle === s ? " is-on" : ""}`}
              title={STATS_STYLE_LABELS[s]}
              onClick={(e) => {
                e.stopPropagation();
                onConfigChange?.({ statsStyle: s });
              }}
            >
              {STATS_STYLE_LABELS[s]}
            </button>
          ))}
        </div>
      ) : null}
      {activeModule === "power" && powerActions.length !== 1 ? (
        <div className="desktop__power-actions">
          {ALL_POWER_ACTIONS.map((id) => (
            <button
              key={id}
              type="button"
              className={`desktop__power-action${powerActions.includes(id) ? " is-on" : ""}${POWER_ACTION_META[id].danger ? " is-danger" : ""}`}
              title={POWER_ACTION_META[id].label}
              onClick={(e) => {
                e.stopPropagation();
                togglePowerAction(id);
              }}
            >
              {POWER_ACTION_META[id].short}
            </button>
          ))}
        </div>
      ) : null}
      <p className="desktop__resize-hint">Drag corner to resize · presets:</p>
      <div className="desktop__sizes">
        {CONTAINER_SIZES.map((s) => (
          <button
            key={s}
            type="button"
            className={`desktop__size${size === s ? " is-on" : ""}`}
            onClick={(e) => {
              e.stopPropagation();
              onResize(s);
            }}
          >
            {SIZE_LABELS[s]}
          </button>
        ))}
      </div>
    </>
  );
}
