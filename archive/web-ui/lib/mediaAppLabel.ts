export function mediaAppLabel(app: string | null | undefined): string | null {
  if (!app) return null;
  const lower = app.toLowerCase();
  if (lower.includes("brave")) return "Brave";
  if (lower.includes("chrome")) return "Chrome";
  if (lower.includes("edge")) return "Edge";
  if (lower.includes("firefox")) return "Firefox";
  if (lower.includes("opera")) return "Opera";
  if (lower.includes("vivaldi")) return "Vivaldi";
  const base = app.split("!").pop() ?? app;
  return base.replace(/\.exe$/i, "");
}
