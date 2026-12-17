import { VOICE_HINTS } from "@/shell/agent/voiceCommands";
import { MicIcon } from "@/shell/icons";

type Props = {
  supported: boolean;
  listening: boolean;
  transcript: string;
  error: string | null;
  onToggle: () => void;
  onClearError: () => void;
  /** Icon-only orb for Dynamic Island row */
  compact?: boolean;
};

export function VoiceAgentButton({
  supported,
  listening,
  transcript,
  error,
  onToggle,
  onClearError,
  compact = false,
}: Props) {
  const hint = VOICE_HINTS.join(" · ");
  const title = supported
    ? listening
      ? "Listening… speak your command now"
      : `Voice agent — click and speak. Try: ${hint} (Ctrl+Shift+V)`
    : "Windows speech engine not available on this PC";

  return (
    <div className={`macbar__voice-wrap${compact ? " macbar__voice-wrap--island" : ""}`}>
      <button
        type="button"
        className={`macbar__voice${listening ? " is-listening" : ""}${!supported ? " is-disabled" : ""}`}
        title={title}
        aria-label={listening ? "Stop listening" : "Start voice command"}
        aria-pressed={listening}
        disabled={!supported || listening}
        onMouseDown={(e) => {
          e.preventDefault();
          e.stopPropagation();
        }}
        onClick={(e) => {
          e.stopPropagation();
          if (listening) return;
          onClearError();
          onToggle();
        }}
      >
        <span className="macbar__voice-icon" aria-hidden="true">
          <MicIcon size={16} />
        </span>
      </button>
      {!compact && listening ? <span className="macbar__voice-live">Listening</span> : null}
      {!compact && transcript && !listening ? (
        <span className="macbar__voice-heard" title={transcript}>
          “{transcript}”
        </span>
      ) : null}
      {!compact && error ? (
        <span className="macbar__voice-error" title={error}>
          {error}
        </span>
      ) : null}
    </div>
  );
}
