import { useAudioMeter } from "@/shell/agent/hooks/useAudioMeter";

type Props = {
  active: boolean;
};

export function LiveSoundBars({ active }: Props) {
  const levels = useAudioMeter(active);

  return (
    <div
      className={`taskbar-now-playing__bars${active ? " is-live" : ""}`}
      aria-hidden="true"
    >
      {levels.map((level, index) => {
        const height = 2 + Math.round(level * 16);
        return (
          <span
            key={index}
            className="taskbar-now-playing__bar"
            style={{ height: `${height}px` }}
          />
        );
      })}
    </div>
  );
}
