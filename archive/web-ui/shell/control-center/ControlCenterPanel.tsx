import { memo, useEffect, useRef, useState } from "react";
import { api } from "@/lib/api";
import type {
  BluetoothStatus,
  ConnectivityLink,
  SystemControlsSnapshot,
  SystemStats,
  WifiNetwork,
} from "@/lib/types";
import { ConnectivityPanel } from "@/shell/control-center/ConnectivityPanel";
import { ALL_POWER_ACTIONS, POWER_ACTION_META } from "@/widgets/types";
import { BoltIcon, CloseIcon, NextIcon, PauseIcon, PlayIcon, PreviousIcon, SunIcon, VolumeIcon } from "@/shell/icons";

type Props = {
  stats: SystemStats | null;
  controls: SystemControlsSnapshot | null;
  controlsBusy: boolean;
  controlsError: string | null;
  ssid: string | null;
  wifiEnabled: boolean;
  wifiNetworks: WifiNetwork[];
  wifiBusy: boolean;
  connectivityBusy: boolean;
  wifiError: string | null;
  bluetooth: BluetoothStatus | null;
  links: ConnectivityLink[];
  joinTarget: WifiNetwork | null;
  joinPassword: string;
  onJoinPasswordChange: (value: string) => void;
  onCancelJoin: () => void;
  onSubmitJoin: (e: React.FormEvent) => void;
  onPickNetwork: (net: WifiNetwork) => void;
  onToggle: (setting: string, enabled: boolean) => void;
  onVolumeCommit: (level: number) => void;
  onVolumeNudge: (direction: "up" | "down") => void;
  onMuteToggle: () => void;
  onBrightnessCommit: (level: number) => void;
  onAdjustStart: () => void;
  onPower: (action: string) => void;
  onMedia: (action: string) => void;
  networkMeta: (net: WifiNetwork) => string;
  onClose?: () => void;
  networkExpanded: boolean;
  onNetworkExpandedChange: (open: boolean) => void;
};

function pct(n: number | null | undefined) {
  if (n == null) return "—";
  return `${Math.round(n)}%`;
}

/** Uncontrolled range — browser moves the thumb; React only updates the label. */
function VolumeSlider({
  volume,
  onCommit,
  onAdjustStart,
}: {
  volume: number;
  onCommit: (level: number) => void;
  onAdjustStart: () => void;
}) {
  const inputRef = useRef<HTMLInputElement>(null);
  const dragging = useRef(false);
  const [label, setLabel] = useState(() => Math.round(volume * 100));

  useEffect(() => {
    if (dragging.current || !inputRef.current) return;
    const next = Math.round(volume * 100);
    inputRef.current.value = String(next);
    setLabel(next);
  }, [volume]);

  return (
    <label className="macbar__control-slider">
      <VolumeIcon size={15} />
      <input
        ref={inputRef}
        type="range"
        min={0}
        max={100}
        step={1}
        defaultValue={Math.round(volume * 100)}
        onPointerDown={(e) => {
          e.stopPropagation();
          dragging.current = true;
          onAdjustStart();
        }}
        onInput={(e) => {
          setLabel(Number(e.currentTarget.value));
        }}
        onPointerUp={(e) => {
          e.stopPropagation();
          dragging.current = false;
          onCommit(Number(e.currentTarget.value) / 100);
        }}
        onPointerCancel={(e) => {
          dragging.current = false;
          onCommit(Number(e.currentTarget.value) / 100);
        }}
      />
      <span className="macbar__control-slider-value">{label}%</span>
    </label>
  );
}

function BrightnessSlider({
  brightness,
  onCommit,
  onAdjustStart,
}: {
  brightness: number;
  onCommit: (level: number) => void;
  onAdjustStart: () => void;
}) {
  const inputRef = useRef<HTMLInputElement>(null);
  const dragging = useRef(false);
  const [label, setLabel] = useState(brightness);

  useEffect(() => {
    if (dragging.current || !inputRef.current) return;
    inputRef.current.value = String(brightness);
    setLabel(brightness);
  }, [brightness]);

  return (
    <label className="macbar__control-slider">
      <SunIcon size={15} />
      <input
        ref={inputRef}
        type="range"
        min={1}
        max={100}
        step={1}
        defaultValue={brightness}
        onPointerDown={(e) => {
          e.stopPropagation();
          dragging.current = true;
          onAdjustStart();
        }}
        onInput={(e) => {
          setLabel(Number(e.currentTarget.value));
        }}
        onPointerUp={(e) => {
          e.stopPropagation();
          dragging.current = false;
          onCommit(Number(e.currentTarget.value));
        }}
        onPointerCancel={(e) => {
          dragging.current = false;
          onCommit(Number(e.currentTarget.value));
        }}
      />
      <span className="macbar__control-slider-value">{label}%</span>
    </label>
  );
}

export const ControlCenterPanel = memo(function ControlCenterPanel({
  stats,
  controls,
  controlsBusy,
  controlsError,
  ssid,
  wifiEnabled,
  wifiNetworks,
  wifiBusy,
  connectivityBusy,
  wifiError,
  bluetooth,
  links,
  joinTarget,
  joinPassword,
  onJoinPasswordChange,
  onCancelJoin,
  onSubmitJoin,
  onPickNetwork,
  onToggle,
  onVolumeCommit,
  onVolumeNudge,
  onMuteToggle,
  onBrightnessCommit,
  onAdjustStart,
  onPower,
  onMedia,
  networkMeta,
  onClose,
  networkExpanded,
  onNetworkExpandedChange,
}: Props) {
  const actionBusy = controlsBusy;
  const networkBusy = wifiBusy || connectivityBusy;
  const error = controlsError || wifiError;
  const volume = controls?.volume ?? 0.5;
  const muted = controls?.muted ?? false;
  const brightness = controls?.brightness;
  const media = controls?.media;

  return (
    <div className="macbar__control-center">
      <div className="macbar__control-center-head">
        <div>
          <strong>Control Center</strong>
          <span className="macbar__control-center-sub">System controls for this PC</span>
        </div>
        {onClose ? (
          <button type="button" className="macbar__control-close" aria-label="Close" onClick={onClose}>
            <CloseIcon size={14} />
          </button>
        ) : null}
      </div>

      {error ? <p className="macbar__wifi-error">{error}</p> : null}

      {media?.title ? (
        <section className="macbar__control-section">
          <div className="macbar__control-section-head">Now Playing</div>
          <div className="macbar__media-card">
            <div className="macbar__media-meta">
              <strong>{media.title}</strong>
              {media.artist ? <span>{media.artist}</span> : null}
            </div>
            <div className="macbar__media-actions">
              <button type="button" disabled={actionBusy} aria-label="Previous" onClick={() => void onMedia("previous")}>
                <PreviousIcon size={16} />
              </button>
              <button type="button" disabled={actionBusy} aria-label={media.playing ? "Pause" : "Play"} onClick={() => void onMedia("toggle")}>
                {media.playing ? <PauseIcon size={16} /> : <PlayIcon size={16} />}
              </button>
              <button type="button" disabled={actionBusy} aria-label="Next" onClick={() => void onMedia("next")}>
                <NextIcon size={16} />
              </button>
            </div>
          </div>
        </section>
      ) : null}

      <section className="macbar__control-section">
        <div className="macbar__control-section-head">
          <span>Sound</span>
          <button
            type="button"
            className={`macbar__control-chip${muted ? " is-on" : ""}`}
            disabled={actionBusy}
            onClick={() => onMuteToggle()}
          >
            {muted ? "Muted" : "Mute"}
          </button>
        </div>
        <div className="macbar__control-slider-row">
          <button
            type="button"
            className="macbar__control-step"
            aria-label="Volume down"
            onClick={() => onVolumeNudge("down")}
          >
            −
          </button>
          <VolumeSlider
            volume={volume}
            onCommit={onVolumeCommit}
            onAdjustStart={onAdjustStart}
          />
          <button
            type="button"
            className="macbar__control-step"
            aria-label="Volume up"
            onClick={() => onVolumeNudge("up")}
          >
            +
          </button>
        </div>
      </section>

      {brightness != null ? (
        <section className="macbar__control-section">
          <div className="macbar__control-section-head">Display</div>
          <BrightnessSlider
            brightness={brightness}
            onCommit={onBrightnessCommit}
            onAdjustStart={onAdjustStart}
          />
        </section>
      ) : null}

      <section className="macbar__control-section">
        <div className="macbar__control-section-head">
          <span>Power</span>
          {stats?.battery_pct != null ? (
            <span className="macbar__control-chip">
              Battery {pct(stats.battery_pct)}
              {stats.battery_charging ? <BoltIcon size={11} aria-label="Charging" /> : null}
            </span>
          ) : null}
        </div>
        <div className="macbar__power-grid">
          {ALL_POWER_ACTIONS.map((id) => {
            const meta = POWER_ACTION_META[id];
            return (
              <button
                key={id}
                type="button"
                className={meta.danger ? "is-danger" : undefined}
                disabled={actionBusy}
                onClick={() => {
                  if (id === "shutdown" && !window.confirm("Shut down this PC now?")) return;
                  void onPower(id);
                }}
              >
                {meta.label}
              </button>
            );
          })}
          <button type="button" disabled={actionBusy} onClick={() => void api.openConnectivitySetting("network")}>
            Settings
          </button>
        </div>
      </section>

      <section className="macbar__control-section macbar__control-section--network">
        <button
          type="button"
          className={`macbar__control-section-toggle${networkExpanded ? " is-open" : ""}`}
          aria-expanded={networkExpanded}
          onClick={() => onNetworkExpandedChange(!networkExpanded)}
        >
          <span>Network &amp; Bluetooth</span>
          <span aria-hidden="true">{networkExpanded ? "−" : "+"}</span>
        </button>
        {networkExpanded ? (
          <ConnectivityPanel
            embedded
            ssid={ssid}
            wifiEnabled={wifiEnabled}
            wifiNetworks={wifiNetworks}
            wifiBusy={networkBusy}
            connectivityBusy={connectivityBusy}
            wifiError={wifiError}
            bluetooth={bluetooth}
            links={links}
            joinTarget={joinTarget}
            joinPassword={joinPassword}
            onJoinPasswordChange={onJoinPasswordChange}
            onCancelJoin={onCancelJoin}
            onSubmitJoin={onSubmitJoin}
            onPickNetwork={onPickNetwork}
            onToggle={onToggle}
            networkMeta={networkMeta}
          />
        ) : (
          <p className="macbar__control-section-hint">
            {ssid ? `Connected to ${ssid}` : "Tap to scan Wi‑Fi and manage connections"}
          </p>
        )}
      </section>
    </div>
  );
});
