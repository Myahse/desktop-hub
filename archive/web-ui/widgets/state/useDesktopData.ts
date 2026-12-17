import { useCallback, useEffect, useRef, useState } from "react";
import { api } from "@/lib/api";
import type { Article, EventItem, MailMessage, SpotifyPlayback } from "@/lib/types";
import { useSystemStatsStream } from "@/shell/hooks/useSystemStatsStream";

/** Stagger network calls so desktop widgets appear instantly and fill in later. */
export function useDesktopData() {
  const [article, setArticle] = useState<Article | null>(null);
  const [event, setEvent] = useState<EventItem | null>(null);
  const [mail, setMail] = useState<MailMessage | null>(null);
  const [mailInbox, setMailInbox] = useState<MailMessage[]>([]);
  const [unread, setUnread] = useState(0);
  const [spotify, setSpotify] = useState<SpotifyPlayback | null>(null);
  const stats = useSystemStatsStream(true);
  const [clock, setClock] = useState(() => new Date());
  const lastMailId = useRef<string | null>(null);
  const mounted = useRef(true);

  const loadCached = useCallback(async () => {
    try {
      const [brief, news] = await Promise.all([
        api.getMorningBrief().catch(() => null),
        api.listArticles(false, 1).catch(() => []),
      ]);
      if (!mounted.current) return;
      setEvent(brief?.events_today[0] ?? brief?.upcoming_events[0] ?? null);
      setArticle(news[0] ?? null);
    } catch {
      /* keep snapshot */
    }
  }, []);

  const loadNetwork = useCallback(async () => {
    try {
      const settings = await api.getPinSettings();
      const [inbox, now] = await Promise.all([
        api.getMailInbox("all", 6).catch(() => []),
        api.getSpotifyPlayback().catch(() => null),
      ]);
      if (!mounted.current) return;
      setMailInbox(inbox);
      setMail(inbox[0] ?? null);
      setUnread(inbox.filter((m) => m.is_unread).length);
      setSpotify(now);
      const top = inbox[0];
      if (settings.notifications && top?.is_unread && top.id !== lastMailId.current) {
        lastMailId.current = top.id;
        await api.sendNotification("Mail", `${top.from}: ${top.subject || "(no subject)"}`);
      }
    } catch {
      /* keep snapshot */
    }
  }, []);

  useEffect(() => {
    mounted.current = true;
    const tick = window.setInterval(() => setClock(new Date()), 1000);

    // Fast: cached DB reads after a short beat so the shell paints first.
    const cachedTimer = window.setTimeout(() => void loadCached(), 400);

    // Slow: IMAP / Spotify — never block the first paint.
    const networkTimer = window.setTimeout(() => void loadNetwork(), 3500);
    const networkPoll = window.setInterval(() => void loadNetwork(), 60000);

    return () => {
      mounted.current = false;
      window.clearInterval(tick);
      window.clearTimeout(cachedTimer);
      window.clearTimeout(networkTimer);
      window.clearInterval(networkPoll);
    };
  }, [loadCached, loadNetwork]);

  return { article, event, mail, mailInbox, unread, spotify, stats, clock };
}
