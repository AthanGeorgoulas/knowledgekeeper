import type { CaptureToastEvent } from "../lib/types";

export function CaptureToast({ event }: { event: CaptureToastEvent }) {
  return (
    <div className="toast">
      <div className="toast-head">
        <span className="toast-dot" />
        Saved from {event.source}
        {event.from_clipboard && (
          <span className="toast-hint"> · via clipboard</span>
        )}
      </div>
      <div className="toast-excerpt">{event.excerpt}…</div>
    </div>
  );
}
