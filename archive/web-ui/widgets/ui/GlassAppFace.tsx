import { useState } from "react";

type Props = {
  name: string;
  /** Image URL (data URI) of the app's icon; the glyph shows without one. */
  icon?: string | null;
  glyph?: string;
};

/**
 * An app on the desktop as the taskbar draws it: a black-glass tile with the icon,
 * its name underneath. The caller wraps it in its own button.
 */
export function GlassAppFace({ name, icon, glyph = "⬚" }: Props) {
  const [broken, setBroken] = useState(false);
  const showImg = Boolean(icon) && !broken;
  return (
    <>
      <span className="glass-app__tile">
        {showImg ? (
          <img src={icon ?? undefined} alt="" draggable={false} onError={() => setBroken(true)} />
        ) : (
          <span className="glass-app__glyph">{glyph}</span>
        )}
      </span>
      <span className="glass-app__label">{name}</span>
    </>
  );
}
