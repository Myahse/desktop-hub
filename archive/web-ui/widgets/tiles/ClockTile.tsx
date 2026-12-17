/** Tall, narrow monoline digits (like a lock screen): one even, rounded stroke, drawn in a
 *  40×100 box so they stay crisp at any size instead of stretching a font. */
const DIGITS: Record<string, string> = {
  "0": "M20 5C9 5 7 14 7 24V76C7 86 9 95 20 95C31 95 33 86 33 76V24C33 14 31 5 20 5Z",
  "1": "M11 16L23 5V95",
  "2": "M8 22C8 11 13 5 20 5C28 5 32 11 32 21C32 36 25 47 8 95H33",
  "3": "M8 15C10 8 14 5 20 5C28 5 32 11 32 23C32 37 27 46 17 46C29 46 33 57 33 73C33 88 28 95 20 95C13 95 9 91 7 84",
  "4": "M26 95V5L7 68H34",
  "5": "M31 5H10L8 45C11 42 15 41 20 41C29 41 33 50 33 68C33 86 28 95 20 95C13 95 9 91 7 84",
  "6": "M30 11C27 7 24 5 20 5C11 5 7 16 7 40V76C7 89 11 95 20 95C29 95 33 89 33 74C33 58 29 49 20 49C13 49 9 54 7 61",
  "7": "M7 5H33L15 95",
  "8": "M20 46C11 46 8 38 8 25C8 12 12 5 20 5C28 5 32 12 32 25C32 38 29 46 20 46C10 46 7 56 7 72C7 88 11 95 20 95C29 95 33 88 33 72C33 56 30 46 20 46Z",
  "9": "M10 89C13 93 16 95 20 95C29 95 33 84 33 60V24C33 11 29 5 20 5C11 5 7 11 7 26C7 42 11 51 20 51C27 51 31 46 33 39",
};

function Glyph({ ch }: { ch: string }) {
  if (ch === ":") {
    return (
      <svg className="dt-clock__colon" viewBox="0 0 14 100" aria-hidden="true">
        <circle cx="7" cy="40" r="3.6" />
        <circle cx="7" cy="62" r="3.6" />
      </svg>
    );
  }
  const d = DIGITS[ch];
  if (!d) return null;
  return (
    <svg className="dt-clock__digit" viewBox="0 0 40 100" aria-hidden="true">
      <path d={d} />
    </svg>
  );
}

/** Hours and minutes only: ticking seconds are motion a resting desktop doesn't need.
 *  The date small on top, the time in tall, thin, see-through digits. */
export function ClockTile({ now }: { now: Date }) {
  const time = new Intl.DateTimeFormat([], { hour: "2-digit", minute: "2-digit", hourCycle: "h23" }).format(now);
  const date = now.toLocaleDateString([], {
    weekday: "long",
    month: "long",
    day: "numeric",
  });
  return (
    <div className="dt-clock">
      <div className="dt-clock__date">{date}</div>
      <div className="dt-clock__time" role="img" aria-label={time}>
        {Array.from(time).map((ch, i) => (
          <Glyph key={i} ch={ch} />
        ))}
      </div>
    </div>
  );
}
