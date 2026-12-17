import { useEffect, useRef, useState } from "react";
import { api } from "@/lib/api";

const BAR_COUNT = 5;
const POLL_MS = 250;
const RENDER_MS = 100;

export function useAudioMeter(active: boolean) {
  const [levels, setLevels] = useState<number[]>(() => new Array(BAR_COUNT).fill(0));
  const peakRef = useRef(0);
  const channelsRef = useRef<number[]>(new Array(BAR_COUNT).fill(0));
  const barsRef = useRef<number[]>(new Array(BAR_COUNT).fill(0));

  useEffect(() => {
    if (!active) {
      setLevels(new Array(BAR_COUNT).fill(0));
      peakRef.current = 0;
      barsRef.current = new Array(BAR_COUNT).fill(0);
      return;
    }

    let alive = true;
    let lastPoll = 0;
    let lastRender = 0;
    let frame = 0;
    const phases = [0, 1.15, 2.35, 0.75, 1.85];
    const speeds = [4.4, 5.1, 3.8, 4.9, 5.6];

    const poll = () => {
      void api.getAudioMeter().then((snap) => {
        if (!alive) return;
        peakRef.current = snap.peak;
        channelsRef.current = snap.channels.length
          ? snap.channels.slice(0, BAR_COUNT)
          : new Array(BAR_COUNT).fill(snap.peak);
      });
    };

    const tick = (time: number) => {
      if (!alive) return;
      if (time - lastPoll >= POLL_MS) {
        lastPoll = time;
        poll();
      }

      const peak = peakRef.current;
      const channels = channelsRef.current;
      const t = time / 1000;
      const next = barsRef.current.map((prev, index) => {
        const channel = channels[index] ?? peak;
        const wobble = 0.42 + 0.58 * Math.abs(Math.sin(t * speeds[index]! + phases[index]!));
        const target = Math.max(channel, peak * 0.35) * wobble;
        return prev * 0.52 + target * 0.48;
      });
      barsRef.current = next;
      if (time - lastRender >= RENDER_MS) {
        lastRender = time;
        setLevels([...next]);
      }
      frame = window.requestAnimationFrame(tick);
    };

    poll();
    frame = window.requestAnimationFrame(tick);
    return () => {
      alive = false;
      window.cancelAnimationFrame(frame);
    };
  }, [active]);

  return levels;
}
