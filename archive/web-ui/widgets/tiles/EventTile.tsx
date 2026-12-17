import type { EventItem } from "@/lib/types";

export function EventTile({ event }: { event: EventItem | null }) {
  if (!event) return <p className="dt-muted">Add events in Hub.</p>;
  return (
    <div className="dt-stack">
      <strong>{event.title}</strong>
      <em>{event.event_type === "birthday" ? `Birthday · ${event.occurs_on}` : event.occurs_on}</em>
    </div>
  );
}
