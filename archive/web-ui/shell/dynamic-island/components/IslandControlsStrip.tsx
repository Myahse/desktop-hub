import { useCallback, useEffect, useState } from "react";
import { api } from "@/lib/api";
import { useIslandMediaControls } from "@/shell/dynamic-island/hooks/useIslandMediaControls";
import { SunIcon, VolumeIcon } from "@/shell/icons";

export function IslandControlsStrip() {
  const { controls, setVolume, toggleMute } = useIslandMediaControls(true);
  const [brightness, setBrightness] = useState<number | null>(null);

  useEffect(() => {
    void api.getSystemControlsQuick().then((snap) => {
      if (snap.brightness != null) setBrightness(snap.brightness);
    });
  }, []);

  const onBrightness = useCallback((level: number) => {
    setBrightness(level);
    void api.setBrightness(level);
  }, []);

  const brightPct = brightness != null ? Math.round(brightness) : null;

  return (
    <div className="di-island-controls">
      {controls ? (
        <label className="di-island-controls__row">
          <VolumeIcon size={15} />
          <input
            type="range"
            min={0}
            max={100}
            value={controls.muted ? 0 : Math.round(controls.volume * 100)}
            aria-label="Volume"
            onClick={(e) => e.stopPropagation()}
            onChange={(e) => void setVolume(Number(e.target.value) / 100)}
          />
          <button type="button" className="di-island-controls__chip" onClick={(e) => { e.stopPropagation(); void toggleMute(); }}>
            {controls.muted ? "Muted" : `${Math.round(controls.volume * 100)}%`}
          </button>
        </label>
      ) : null}
      {brightPct != null && onBrightness ? (
        <label className="di-island-controls__row">
          <SunIcon size={15} />
          <input
            type="range"
            min={0}
            max={100}
            value={brightPct}
            aria-label="Brightness"
            onClick={(e) => e.stopPropagation()}
            onChange={(e) => onBrightness(Number(e.target.value))}
          />
          <span className="di-island-controls__chip">{brightPct}%</span>
        </label>
      ) : null}
    </div>
  );
}
