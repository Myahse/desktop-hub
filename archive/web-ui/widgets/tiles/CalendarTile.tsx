export function CalendarTile({ now }: { now: Date }) {
  const year = now.getFullYear();
  const month = now.getMonth();
  const today = now.getDate();
  const monthName = now.toLocaleDateString([], { month: "long" });
  const firstDay = new Date(year, month, 1).getDay();
  const daysInMonth = new Date(year, month + 1, 0).getDate();
  const cells: (number | null)[] = [];
  for (let i = 0; i < firstDay; i++) cells.push(null);
  for (let d = 1; d <= daysInMonth; d++) cells.push(d);
  // Short tiles show only this week (see the container query on .is-other-week).
  const todayWeek = Math.floor((firstDay + today - 1) / 7);

  return (
    <div className="dt-calendar">
      <div className="dt-calendar__head">
        <strong>{monthName}</strong>
        <span>{year}</span>
      </div>
      <div className="dt-calendar__grid">
        {["S", "M", "T", "W", "T", "F", "S"].map((d) => (
          <span key={d} className="dt-calendar__dow">
            {d}
          </span>
        ))}
        {cells.map((d, i) => (
          <span
            key={i}
            className={`dt-calendar__day${d === today ? " is-today" : ""}${d && d < today ? " is-past" : ""}${d ? "" : " is-empty"}${Math.floor(i / 7) === todayWeek ? "" : " is-other-week"}`}
          >
            {d ?? ""}
          </span>
        ))}
      </div>
    </div>
  );
}
