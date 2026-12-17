import { useCallback, useEffect, useRef, useState } from "react";
import { api } from "@/lib/api";
import { parseVoiceCommand, type VoiceCommand } from "@/shell/agent/voiceCommands";

export type VoiceExecutor = (command: VoiceCommand) => void | Promise<void>;

const LISTEN_SECONDS = 12;

export function useVoiceAgent(execute: VoiceExecutor, enabled = true) {
  const [listening, setListening] = useState(false);
  const [processing, setProcessing] = useState(false);
  const [transcript, setTranscript] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [supported, setSupported] = useState(false);
  const executeRef = useRef(execute);
  const busyRef = useRef(false);
  executeRef.current = execute;

  useEffect(() => {
    if (!enabled) {
      setSupported(false);
      return;
    }
    void api.voiceIsAvailable().then(setSupported).catch(() => setSupported(false));
  }, [enabled]);

  const start = useCallback(async () => {
    if (busyRef.current) return;
    if (!(await api.voiceIsAvailable())) {
      setError("Windows speech engine unavailable");
      return;
    }
    busyRef.current = true;
    setError(null);
    setTranscript("");
    setListening(true);
    try {
      const text = (await api.voiceListenOnce(LISTEN_SECONDS)).trim();
      if (!text) {
        setError(
          "No speech heard. Allow microphone for Desktop Hub under Settings → Privacy → Microphone.",
        );
        return;
      }
      setTranscript(text);
      const command = parseVoiceCommand(text);
      if (command) {
        if (command.type === "stopListening") return;
        setProcessing(true);
        try {
          await executeRef.current(command);
        } finally {
          setProcessing(false);
        }
      } else {
        setError(`Didn't understand: "${text}"`);
      }
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setListening(false);
      busyRef.current = false;
    }
  }, []);

  const toggle = useCallback(() => {
    if (busyRef.current) return;
    void start();
  }, [start]);

  return {
    supported,
    listening,
    processing,
    transcript,
    error,
    start,
    toggle,
    clearError: () => setError(null),
  };
}
