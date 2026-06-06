import type { Clip } from "../lib/types";
import { SOURCE_COLORS, SOURCE_LABELS } from "../lib/types";
import { excerpt, hostFromUrl, relativeTime } from "../lib/format";

interface Props {
  clip: Clip;
  selected: boolean;
  onClick: () => void;
  onOpen?: () => void;
}

export function ClipCard({ clip, selected, onClick, onOpen }: Props) {
  const host = hostFromUrl(clip.source_url);
  const sourceLabel = SOURCE_LABELS[clip.source_type] ?? "Other";
  const sourceColor = SOURCE_COLORS[clip.source_type] ?? "#94a3b8";

  return (
    <button
      className={"clip-card " + (selected ? "selected" : "")}
      onClick={onClick}
      onDoubleClick={onOpen}
    >
      <div className="clip-card-head">
        <span
          className="source-badge"
          style={{ background: sourceColor + "22", color: sourceColor }}
        >
          {sourceLabel}
        </span>
        {clip.notebook_name && (
          <span className="notebook-chip">{clip.notebook_name}</span>
        )}
        <span className="clip-time">{relativeTime(clip.created_at)}</span>
      </div>

      {clip.title && <div className="clip-title">{clip.title}</div>}

      {clip.summary && (
        <div className="clip-summary">{excerpt(clip.summary, 140)}</div>
      )}

      <div className="clip-content">{excerpt(clip.content, 240)}</div>

      <div className="clip-card-foot">
        {clip.tags.slice(0, 5).map((t) => (
          <span key={t} className="tag-chip">#{t}</span>
        ))}
        {host && <span className="host-chip">{host}</span>}
      </div>
    </button>
  );
}
