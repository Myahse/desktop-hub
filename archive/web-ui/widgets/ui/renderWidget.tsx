import type { DesktopTile } from "@/widgets/types";
import type { useDesktopData } from "@/widgets/state/useDesktopData";
import { ContainerTile } from "@/widgets/tiles/ContainerTile";

export { renderModule } from "@/widgets/ui/renderModule";

type RenderOpts = {
  edit?: boolean;
  selected?: boolean;
  onTitleChange?: (title: string) => void;
  onConfigChange?: (patch: Partial<NonNullable<DesktopTile["config"]>>) => void;
};

export function renderWidget(
  tile: DesktopTile,
  data: ReturnType<typeof useDesktopData>,
  opts: RenderOpts = {},
) {
  return (
    <ContainerTile
      tile={tile}
      data={data}
      edit={opts.edit}
      selected={opts.selected}
      onTitleChange={opts.onTitleChange}
      onConfigChange={opts.onConfigChange}
    />
  );
}
