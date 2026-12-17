import { openUrl } from "@tauri-apps/plugin-opener";
import type { MailMessage } from "@/lib/types";

type Props = {
  inbox: MailMessage[];
  unread: number;
};

export function SidebarMailSection({ inbox, unread }: Props) {
  if (inbox.length === 0) {
    return (
      <p className="wp-section__empty">
        {unread > 0
          ? `${unread} unread — connect Gmail in Hub for previews.`
          : "Connect Gmail in Hub to show mail here."}
      </p>
    );
  }

  return (
    <ul className="wp-mail-list">
      {inbox.map((mail) => (
        <li key={mail.id}>
          <button
            type="button"
            className={`wp-mail-item${mail.is_unread ? " is-unread" : ""}`}
            onClick={() => {
              if (mail.web_link) void openUrl(mail.web_link);
            }}
          >
            <span className="wp-mail-item__meta">
              {mail.is_unread ? <span className="wp-mail-item__dot" aria-hidden="true" /> : null}
              <span className="wp-mail-item__from">{mail.from}</span>
              <span className="wp-mail-item__provider">{mail.provider}</span>
            </span>
            <span className="wp-mail-item__subject">{mail.subject || "(no subject)"}</span>
            {mail.preview ? (
              <span className="wp-mail-item__preview">{mail.preview}</span>
            ) : null}
          </button>
        </li>
      ))}
    </ul>
  );
}
