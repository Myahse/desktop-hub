export function formatBytes(n: number): string {
  if (n >= 1_073_741_824) return `${(n / 1_073_741_824).toFixed(1)} GB`;
  if (n >= 1_048_576) return `${(n / 1_048_576).toFixed(1)} MB`;
  if (n >= 1024) return `${(n / 1024).toFixed(0)} KB`;
  return `${n} B`;
}

export function formatSpeed(bps: number | null | undefined): string {
  if (bps == null || bps <= 0) return "";
  return `${formatBytes(bps)}/s`;
}

export function formatEta(sec: number | null | undefined): string {
  if (sec == null || sec <= 0) return "";
  if (sec < 60) return `${sec}s left`;
  const min = Math.floor(sec / 60);
  const rem = sec % 60;
  if (sec < 3600) {
    return rem > 0 ? `${min}m ${rem}s left` : `${min}m left`;
  }
  const hr = Math.floor(sec / 3600);
  const mins = Math.floor((sec % 3600) / 60);
  return mins > 0 ? `${hr}h ${mins}m left` : `${hr}h left`;
}

export function formatDownloadProgress(
  receivedBytes: number | null | undefined,
  totalBytes: number | null | undefined,
): string {
  const received = formatBytes(receivedBytes ?? 0);
  if (totalBytes != null && totalBytes > 0) {
    return `${received} / ${formatBytes(totalBytes)}`;
  }
  return received;
}
