import { useEffect, useState } from "react";
import type { DesktopTile } from "../types";
import type { useDesktopData } from "@/widgets/state/useDesktopData";
import { renderModule } from "@/widgets/ui/renderModule";

type Props = {
  tile: DesktopTile;
  data: ReturnType<typeof useDesktopData>;
  edit?: boolean;
  selected?: boolean;
  onTitleChange?: (title: string) => void;
  onConfigChange?: (patch: Partial<NonNullable<DesktopTile["config"]>>) => void;
};

export function ContainerTile({
  tile,
  data,
  edit = false,
  selected = false,
  onTitleChange,
  onConfigChange,
}: Props) {
  const storedTitle = tile.config?.title ?? "";
  const [titleDraft, setTitleDraft] = useState(storedTitle);
  const module = tile.config?.module ?? null;
  const iconPicking = edit && selected && module === "icons";

  useEffect(() => {
    setTitleDraft(storedTitle);
  }, [tile.id, storedTitle]);

  const commitTitle = () => {
    const next = titleDraft.trim() || "Widget";
    setTitleDraft(next);
    onTitleChange?.(next);
  };

  const compactChrome = !edit || module === "power";

  return (
    <div className={`dt-container${compactChrome ? " dt-container--compact" : ""}`}>
      {edit ? (
      <header className="dt-container__head">
        {selected ? (
          <input
            className="dt-container__title-input"
            type="text"
            value={titleDraft}
            placeholder="Widget name"
            onClick={(e) => e.stopPropagation()}
            onChange={(e) => setTitleDraft(e.target.value)}
            onBlur={commitTitle}
            onKeyDown={(e) => {
              if (e.key === "Enter") {
                e.currentTarget.blur();
              }
            }}
          />
        ) : (
          <span className="dt-container__title">{storedTitle.trim() || "Widget"}</span>
        )}
      </header>
      ) : null}
      <div className="dt-container__body">
        {module ? (
          renderModule(module, tile, data, {
            edit,
            picking: iconPicking,
            onConfigChange,
          })
        ) : edit ? (
          <p className="dt-container__empty">Choose content for this container</p>
        ) : (
          <p className="dt-container__empty dt-muted">Empty container</p>
        )}
      </div>
    </div>
  );
}
