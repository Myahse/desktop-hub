import type { DesktopTile, WidgetModuleKind } from "@/widgets/types";
import type { useDesktopData } from "@/widgets/state/useDesktopData";
import { CalendarTile } from "@/widgets/tiles/CalendarTile";
import { ClockTile } from "@/widgets/tiles/ClockTile";
import { EventTile } from "@/widgets/tiles/EventTile";
import { MailTile } from "@/widgets/tiles/MailTile";
import { MusicTile } from "@/widgets/tiles/MusicTile";
import { NewsTile } from "@/widgets/tiles/NewsTile";
import { PhotoTile } from "@/widgets/tiles/PhotoTile";
import { QuoteTile } from "@/widgets/tiles/QuoteTile";
import { IconsTile } from "@/widgets/tiles/IconsTile";
import { StatsTile } from "@/widgets/tiles/StatsTile";
import { PowerTile } from "@/widgets/tiles/PowerTile";
import { ShijimaTile } from "@/widgets/tiles/ShijimaTile";
import { AppsTile, AppTile } from "@/widgets/tiles/AppsTile";
import { libWidget } from "@/widgets/library";

type ModuleOpts = {
  edit?: boolean;
  picking?: boolean;
  onConfigChange?: (patch: Partial<NonNullable<DesktopTile["config"]>>) => void;
};

export function renderModule(
  module: WidgetModuleKind,
  tile: DesktopTile,
  data: ReturnType<typeof useDesktopData>,
  opts: ModuleOpts = {},
) {
  switch (module) {
    case "clock":
      return <ClockTile now={data.clock} />;
    case "stats":
      return (
        <StatsTile stats={data.stats} style={tile.config?.statsStyle ?? "dial"} />
      );
    case "music":
      return <MusicTile spotify={data.spotify} />;
    case "mail":
      return <MailTile mail={data.mail} unread={data.unread} />;
    case "news":
      return <NewsTile article={data.article} />;
    case "calendar":
      return <CalendarTile now={data.clock} />;
    case "event":
      return <EventTile event={data.event} />;
    case "quote":
      return <QuoteTile quote={tile.config?.quote ?? ""} />;
    case "photo":
      return <PhotoTile url={tile.config?.photoUrl ?? ""} />;
    case "icons":
      return (
        <IconsTile
          paths={tile.config?.iconPaths ?? []}
          edit={opts.edit}
          picking={opts.picking}
          onPathsChange={(iconPaths) => opts.onConfigChange?.({ iconPaths })}
        />
      );
    case "power":
      return <PowerTile actions={tile.config?.powerActions} />;
    case "shijima":
      return <ShijimaTile edit={opts.edit} />;
    case "apps":
      return (
        <AppsTile
          group={tile.config?.appGroup ?? "custom"}
          paths={tile.config?.appPaths ?? []}
          edit={opts.edit}
          onPathsChange={(appPaths) => opts.onConfigChange?.({ appPaths })}
          layout={tile.config?.appLayout ?? "grid"}
          onLayoutChange={(appLayout) => opts.onConfigChange?.({ appLayout })}
        />
      );
    case "app":
      return (
        <AppTile path={tile.config?.appPath ?? ""} edit={opts.edit} onPick={(appPath) => opts.onConfigChange?.({ appPath })} />
      );
    case "lib": {
      const def = libWidget(tile.config?.libId);
      if (!def) return null;
      const Comp = def.Component;
      return (
        <Comp
          tileId={tile.id}
          data={data}
          size={tile.size ?? def.sizes[0]}
          style={tile.config?.libStyle ?? "default"}
          options={{ ...(def.defaults ?? {}), ...(tile.config?.libOptions ?? {}) }}
          setOptions={(patch) => opts.onConfigChange?.({ libOptions: { ...(tile.config?.libOptions ?? {}), ...patch } })}
          edit={Boolean(opts.edit)}
          preview={tile.id.startsWith("gallery-")}
        />
      );
    }
    default:
      return null;
  }
}
