import { useCallback, useEffect, useState } from "react";
import { api } from "@/lib/api";
import type {
  BluetoothStatus,
  ConnectivityLink,
  ConnectivitySnapshot,
  NetworkStatus,
  WifiNetwork,
} from "@/lib/types";

function applySnapshot(
  snap: ConnectivitySnapshot,
  setters: {
    setNetwork: (v: NetworkStatus) => void;
    setWifiNetworks: (v: WifiNetwork[]) => void;
    setBluetooth: (v: BluetoothStatus) => void;
    setConnectivityLinks: (v: ConnectivityLink[]) => void;
    setWifiEnabled: (v: boolean) => void;
  },
) {
  setters.setNetwork(snap.wifi.current);
  setters.setWifiNetworks(snap.wifi.networks);
  setters.setBluetooth(snap.bluetooth);
  setters.setConnectivityLinks(snap.links);
  setters.setWifiEnabled(snap.wifiEnabled);
}

export function useMenuBarStatus(fullPanel = false) {
  const [network, setNetwork] = useState<NetworkStatus | null>(null);
  const [wifiNetworks, setWifiNetworks] = useState<WifiNetwork[]>([]);
  const [wifiEnabled, setWifiEnabled] = useState(true);
  const [bluetooth, setBluetooth] = useState<BluetoothStatus | null>(null);
  const [connectivityLinks, setConnectivityLinks] = useState<ConnectivityLink[]>([]);
  const [wifiBusy, setWifiBusy] = useState(false);
  const [connectivityBusy, setConnectivityBusy] = useState(false);
  const [wifiError, setWifiError] = useState<string | null>(null);

  const applySnap = useCallback((snap: ConnectivitySnapshot) => {
    applySnapshot(snap, {
      setNetwork,
      setWifiNetworks,
      setBluetooth,
      setConnectivityLinks,
      setWifiEnabled,
    });
  }, []);

  const refreshLight = useCallback(async () => {
    try {
      const status = await api.getNetworkStatus();
      setNetwork(status);
    } catch {
      setNetwork(null);
    }
  }, []);

  const refreshFull = useCallback(async () => {
    try {
      const snap = await api.getConnectivityPanel();
      applySnap(snap);
    } catch {
      setNetwork(null);
      setWifiNetworks([]);
      setBluetooth(null);
      setConnectivityLinks([]);
      setWifiEnabled(true);
    }
  }, [applySnap]);

  useEffect(() => {
    let alive = true;
    const runLight = async () => {
      if (!alive) return;
      await refreshLight();
    };
    void runLight();
    const lightTimer = window.setInterval(() => void runLight(), 15000);
    return () => {
      alive = false;
      window.clearInterval(lightTimer);
    };
  }, [refreshLight]);

  useEffect(() => {
    if (!fullPanel) return;
    let alive = true;
    const runFull = async () => {
      if (!alive) return;
      await refreshFull();
    };
    const boot = window.setTimeout(() => void runFull(), 350);
    const fullTimer = window.setInterval(() => void runFull(), 20000);
    return () => {
      alive = false;
      window.clearTimeout(boot);
      window.clearInterval(fullTimer);
    };
  }, [fullPanel, refreshFull]);

  const refresh = useCallback(async () => {
    if (fullPanel) await refreshFull();
    else await refreshLight();
  }, [fullPanel, refreshFull, refreshLight]);

  const connect = useCallback(
    async (ssid: string, password?: string) => {
      setWifiBusy(true);
      setWifiError(null);
      try {
        await api.connectWifi(ssid, password ?? null);
        await refresh();
      } catch (e) {
        const msg = e instanceof Error ? e.message : String(e);
        setWifiError(msg);
        await refresh();
        throw e;
      } finally {
        setWifiBusy(false);
      }
    },
    [refresh],
  );

  const toggleConnectivity = useCallback(
    async (setting: string, enabled: boolean) => {
      setConnectivityBusy(true);
      setWifiError(null);
      try {
        const snap = await api.setConnectivityToggle(setting, enabled);
        applySnap(snap);
      } catch (e) {
        const msg = e instanceof Error ? e.message : String(e);
        setWifiError(msg);
        await refresh();
      } finally {
        setConnectivityBusy(false);
      }
    },
    [applySnap, refresh],
  );

  return {
    network,
    wifiNetworks,
    wifiEnabled,
    bluetooth,
    connectivityLinks,
    wifiBusy,
    connectivityBusy,
    wifiError,
    setWifiError,
    refreshWifi: refresh,
    connectWifi: connect,
    toggleConnectivity,
  };
}
