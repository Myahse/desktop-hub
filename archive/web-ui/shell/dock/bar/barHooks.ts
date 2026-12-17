import { useCallback, useEffect, useState } from "react";
import { api } from "@/lib/api";
import type { EventItem, KeyboardLayouts } from "@/lib/types";

/** The current time, ticking on the boundary of `stepMs` (1000 = each second). */
export function useNow(stepMs = 1000, enabled = true) {
  const [now, setNow] = useState(() => new Date());
  useEffect(() => {
    if (!enabled) return;
    let timer = 0;
    const tick = () => {
      setNow(new Date());
      timer = window.setTimeout(tick, stepMs - (Date.now() % stepMs) + 5);
    };
    timer = window.setTimeout(tick, stepMs - (Date.now() % stepMs) + 5);
    return () => window.clearTimeout(timer);
  }, [stepMs, enabled]);
  return now;
}

const LAYOUT_POLL_MS = 1500;

/** Keyboard layout of the app in front, refreshed while the bar is shown. */
export function useKeyboardLayout(enabled: boolean) {
  const [layouts, setLayouts] = useState<KeyboardLayouts | null>(null);

  useEffect(() => {
    if (!enabled) return;
    let alive = true;
    const refresh = () =>
      void api
        .keyboardLayouts()
        .then((next) => {
          if (alive) setLayouts(next);
        })
        .catch(() => undefined);
    refresh();
    const timer = window.setInterval(refresh, LAYOUT_POLL_MS);
    return () => {
      alive = false;
      window.clearInterval(timer);
    };
  }, [enabled]);

  const switchTo = useCallback(async (id: number | null) => {
    try {
      setLayouts(await api.switchKeyboardLayout(id));
    } catch {
      /* the next poll shows the real state */
    }
  }, []);

  return { layouts, switchTo };
}

const EVENTS_POLL_MS = 5 * 60 * 1000;

/** The Hub's events (birthdays, reminders, events), for the calendar tile. */
export function useCalendarEvents(enabled: boolean) {
  const [events, setEvents] = useState<EventItem[]>([]);

  const refresh = useCallback(() => {
    void api
      .listEvents()
      .then(setEvents)
      .catch(() => undefined);
  }, []);

  useEffect(() => {
    if (!enabled) return;
    refresh();
    const timer = window.setInterval(refresh, EVENTS_POLL_MS);
    return () => window.clearInterval(timer);
  }, [enabled, refresh]);

  return { events, refresh };
}

/** Local calendar day as YYYY-MM-DD (the format events are stored in). */
export function dayKey(date: Date) {
  const y = date.getFullYear();
  const m = String(date.getMonth() + 1).padStart(2, "0");
  const d = String(date.getDate()).padStart(2, "0");
  return `${y}-${m}-${d}`;
}

/** The date an event next falls on, from `from` onward; annual events repeat. */
export function nextOccurrence(event: EventItem, from: Date): Date | null {
  const [y, m, d] = event.occurs_on.slice(0, 10).split("-").map(Number);
  if (!y || !m || !d) return null;
  const start = new Date(from.getFullYear(), from.getMonth(), from.getDate());
  if (!event.annual) {
    const at = new Date(y, m - 1, d);
    return at >= start ? at : null;
  }
  let at = new Date(start.getFullYear(), m - 1, d);
  if (at < start) at = new Date(start.getFullYear() + 1, m - 1, d);
  return at;
}

/** Events falling on `day`, annual ones included. */
export function eventsOn(events: EventItem[], day: Date) {
  const key = dayKey(day);
  const md = key.slice(5);
  return events.filter((event) => {
    const on = event.occurs_on.slice(0, 10);
    return event.annual ? on.slice(5) === md : on === key;
  });
}
