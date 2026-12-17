import { useEffect, useRef } from "react";
import { api } from "@/lib/api";
import type { BluetoothStatus, ConnectivityLink, WifiNetwork } from "@/lib/types";

type Props = {
  embedded?: boolean;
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
  networkMeta: (net: WifiNetwork) => string;
};

function ToggleSwitch({
  checked,
  disabled,
  label,
  onChange,
}: {
  checked: boolean;
  disabled?: boolean;
  label: string;
  onChange: (next: boolean) => void;
}) {
  return (
    <button
      type="button"
      className={`macbar__toggle${checked ? " is-on" : ""}`}
      role="switch"
      aria-checked={checked}
      aria-label={label}
      disabled={disabled}
      onClick={() => onChange(!checked)}
    />
  );
}

function linkMeta(link: ConnectivityLink) {
  if (link.detail) return link.detail;
  if (link.enabled === true) return "On";
  if (link.enabled === false) return "Off";
  return null;
}

export function ConnectivityPanel({
  embedded = false,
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
  networkMeta,
}: Props) {
  const joinPasswordRef = useRef<HTMLInputElement>(null);
  const busy = wifiBusy || connectivityBusy;

  useEffect(() => {
    if (joinTarget) joinPasswordRef.current?.focus();
  }, [joinTarget]);

  async function handleLinkClick(link: ConnectivityLink) {
    if (link.id === "screenshare") {
      await api.launchConnectivityAction("screenshare");
      return;
    }
    if (link.id === "network") {
      await api.openConnectivitySetting("network");
    }
  }

  return (
    <div className={`macbar__connectivity-panel${embedded ? " macbar__connectivity-panel--embedded" : ""}`}>
      {!embedded ? (
        <div className="macbar__connectivity-head">
          <strong>Network</strong>
          <span className="macbar__connectivity-sub">Wi‑Fi, Bluetooth, and more</span>
        </div>
      ) : null}

      {wifiError ? <p className="macbar__wifi-error">{wifiError}</p> : null}

      <section className="macbar__connectivity-section">
        <div className="macbar__connectivity-section-head macbar__connectivity-section-head--row">
          <div className="macbar__connectivity-section-title">
            <span>Wi‑Fi</span>
            {ssid && wifiEnabled ? (
              <span className="macbar__connectivity-badge">{ssid}</span>
            ) : null}
          </div>
          <ToggleSwitch
            checked={wifiEnabled}
            disabled={busy}
            label="Wi‑Fi"
            onChange={(next) => onToggle("wifi", next)}
          />
        </div>
        {!wifiEnabled ? (
          <p className="macbar__connectivity-empty">Wi‑Fi is off</p>
        ) : joinTarget ? (
          <form className="macbar__wifi-join" onSubmit={(e) => void onSubmitJoin(e)}>
            <p className="macbar__wifi-join-title">Join “{joinTarget.ssid}”</p>
            <input
              ref={joinPasswordRef}
              className="macbar__wifi-join-input"
              type="password"
              value={joinPassword}
              placeholder="Network password"
              autoComplete="off"
              onChange={(e) => onJoinPasswordChange(e.target.value)}
            />
            <div className="macbar__wifi-join-actions">
              <button
                type="button"
                className="macbar__wifi-join-cancel"
                disabled={busy}
                onClick={onCancelJoin}
              >
                Cancel
              </button>
              <button
                type="submit"
                className="macbar__wifi-join-submit"
                disabled={busy || joinPassword.trim().length === 0}
              >
                {wifiBusy ? "Connecting…" : "Connect"}
              </button>
            </div>
          </form>
        ) : (
          <ul className="macbar__wifi-list">
            {wifiNetworks.length === 0 ? (
              <li className="macbar__wifi-empty">Scanning networks…</li>
            ) : (
              wifiNetworks.map((net) => (
                <li key={net.ssid}>
                  <button
                    type="button"
                    className={`macbar__wifi-item${net.connected ? " is-connected" : ""}${net.saved ? " is-known" : ""}${busy ? " is-busy" : ""}`}
                    disabled={busy || net.connected || (!net.inRange && !net.saved)}
                    onClick={() => void onPickNetwork(net)}
                  >
                    <span className="macbar__wifi-item-name">{net.ssid}</span>
                    <span className="macbar__wifi-item-meta">{networkMeta(net)}</span>
                  </button>
                </li>
              ))
            )}
          </ul>
        )}
        <button
          type="button"
          className="macbar__connectivity-link"
          onClick={() => void api.openConnectivitySetting("wifi")}
        >
          Wi‑Fi Settings…
        </button>
      </section>

      <section className="macbar__connectivity-section">
        <div className="macbar__connectivity-section-head macbar__connectivity-section-head--row">
          <span>Bluetooth</span>
          {bluetooth?.available ? (
            <ToggleSwitch
              checked={bluetooth.enabled}
              disabled={busy}
              label="Bluetooth"
              onChange={(next) => onToggle("bluetooth", next)}
            />
          ) : null}
        </div>
        {bluetooth?.available ? (
          bluetooth.enabled ? (
            bluetooth.devices.length > 0 ? (
              <ul className="macbar__connectivity-list">
                {bluetooth.devices.map((device) => (
                  <li key={device.name} className="macbar__connectivity-row">
                    <div className="macbar__connectivity-row-main">
                      <span className="macbar__connectivity-item-name">{device.name}</span>
                      <span className="macbar__connectivity-item-meta">
                        {device.connected ? "Connected" : "Paired"}
                      </span>
                    </div>
                  </li>
                ))}
              </ul>
            ) : (
              <p className="macbar__connectivity-empty">No paired devices</p>
            )
          ) : (
            <p className="macbar__connectivity-empty">Bluetooth is off</p>
          )
        ) : (
          <p className="macbar__connectivity-empty">Bluetooth not available</p>
        )}
        <button
          type="button"
          className="macbar__connectivity-link"
          onClick={() => void api.openConnectivitySetting("bluetooth")}
        >
          Bluetooth Settings…
        </button>
      </section>

      <section className="macbar__connectivity-section macbar__connectivity-section--links">
        <div className="macbar__connectivity-section-head">
          <span>More</span>
        </div>
        <ul className="macbar__connectivity-list">
          {links.map((link) => {
            const meta = linkMeta(link);
            return (
              <li key={link.id}>
                {link.toggleable ? (
                  <div className="macbar__connectivity-row">
                    <div className="macbar__connectivity-row-main">
                      <span className="macbar__connectivity-item-name">{link.label}</span>
                      {meta ? (
                        <span
                          className={`macbar__connectivity-item-meta${link.enabled === true ? " is-on" : ""}${link.enabled === false ? " is-off" : ""}`}
                        >
                          {meta}
                        </span>
                      ) : null}
                    </div>
                    <ToggleSwitch
                      checked={link.enabled === true}
                      disabled={busy}
                      label={link.label}
                      onChange={(next) => onToggle(link.id, next)}
                    />
                  </div>
                ) : (
                  <button
                    type="button"
                    className="macbar__connectivity-item"
                    disabled={busy}
                    onClick={() => void handleLinkClick(link)}
                  >
                    <span className="macbar__connectivity-item-name">{link.label}</span>
                    {meta ? <span className="macbar__connectivity-item-meta">{meta}</span> : null}
                  </button>
                )}
              </li>
            );
          })}
        </ul>
      </section>
    </div>
  );
}
