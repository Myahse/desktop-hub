import { openUrl } from "@tauri-apps/plugin-opener";
import type { MailMessage } from "@/lib/types";

export function MailTile({ mail, unread }: { mail: MailMessage | null; unread: number }) {
  if (!mail) {
    return <p className="dt-muted">Connect Gmail in Hub to show mail here.</p>;
  }
  const status = unread > 1 ? `${unread} unread` : mail.is_unread ? "Unread" : null;
  return (
    <button
      type="button"
      className="dt-hit"
      onClick={() => {
        if (mail.web_link) void openUrl(mail.web_link);
      }}
    >
      <strong>{mail.subject || "(no subject)"}</strong>
      <em>{status ? `${mail.from} · ${status}` : mail.from}</em>
    </button>
  );
}
