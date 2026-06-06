import { useEffect, useState } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import type { Clip, ClipUpdate, Notebook } from "../lib/types";
import { SOURCE_COLORS, SOURCE_LABELS } from "../lib/types";
import { hostFromUrl, relativeTime } from "../lib/format";
import { TagEditor } from "./TagEditor";
import { api } from "../lib/api";

interface Props {
  clip: Clip | null;
  notebooks: Notebook[];
  allTags: string[];
  onChange: (patch: ClipUpdate) => Promise<void> | void;
  onDelete: () => void;
  onReenqueueAi: () => void;
  onOpenReader: () => void;
}

export function ClipDetail({
  clip,
  notebooks,
  allTags,
  onChange,
  onDelete,
  onReenqueueAi,
  onOpenReader,
}: Props) {
  const [title, setTitle] = useState(clip?.title ?? "");
  const [content, setContent] = useState(clip?.content ?? "");
  const [notes, setNotes] = useState(clip?.notes ?? "");
  const [related, setRelated] = useState<Clip[]>([]);

  useEffect(() => {
    setTitle(clip?.title ?? "");
    setContent(clip?.content ?? "");
    setNotes(clip?.notes ?? "");
    if (clip) {
      api.relatedClips(clip.id, 5).then(setRelated).catch(() => setRelated([]));
    } else {
      setRelated([]);
    }
  }, [clip?.id]); // eslint-disable-line react-hooks/exhaustive-deps

  if (!clip) {
    return (
      <div className="detail-empty">
        <p>Select a clip to inspect it.</p>
      </div>
    );
  }

  const sourceColor = SOURCE_COLORS[clip.source_type] ?? "#94a3b8";
  const sourceLabel = SOURCE_LABELS[clip.source_type] ?? "Other";
  const host = hostFromUrl(clip.source_url);

  return (
    <div className="detail-pane">
      <header className="detail-head">
        <span
          className="source-badge"
          style={{ background: sourceColor + "22", color: sourceColor }}
        >
          {sourceLabel}
        </span>
        {clip.source_app && (
          <span className="muted small">{clip.source_app}</span>
        )}
        <span className="muted small">· {relativeTime(clip.created_at)}</span>
        <div className="spacer" />
        <button className="ghost-btn" onClick={onOpenReader} title="Open reader (large view)">
          ⤢ Read
        </button>
        <button className="ghost-btn" onClick={onReenqueueAi} title="Re-run AI">
          ↻ AI
        </button>
        <button className="danger-btn" onClick={onDelete} title="Delete">
          Delete
        </button>
      </header>

      <input
        className="title-input"
        type="text"
        value={title}
        placeholder="Untitled — AI will suggest one"
        onChange={(e) => setTitle(e.target.value)}
        onBlur={() => {
          if (title !== (clip.title ?? "")) onChange({ title });
        }}
      />

      {clip.source_url && (
        <button
          className="source-link"
          onClick={() => openUrl(clip.source_url!).catch(() => {})}
          title={clip.source_url}
        >
          {host ?? clip.source_url}
          {clip.source_title ? ` — ${clip.source_title}` : ""}
        </button>
      )}

      {clip.summary && (
        <blockquote className="ai-summary">{clip.summary}</blockquote>
      )}

      <section className="detail-section">
        <label className="section-label">Content</label>
        <textarea
          className="content-editor"
          value={content}
          onChange={(e) => setContent(e.target.value)}
          onBlur={() => {
            if (content !== clip.content) onChange({ content });
          }}
        />
      </section>

      <section className="detail-section">
        <label className="section-label">My notes</label>
        <textarea
          className="notes-editor"
          value={notes}
          placeholder="Why is this important? What does it relate to?"
          onChange={(e) => setNotes(e.target.value)}
          onBlur={() => {
            if (notes !== clip.notes) onChange({ notes });
          }}
        />
      </section>

      <section className="detail-section row">
        <div>
          <label className="section-label">Notebook</label>
          <select
            value={clip.notebook_id ?? ""}
            onChange={(e) =>
              onChange({
                notebook_id: e.target.value ? Number(e.target.value) : null,
              })
            }
          >
            <option value="">— none —</option>
            {notebooks.map((nb) => (
              <option key={nb.id} value={nb.id}>
                {nb.name}
              </option>
            ))}
          </select>
        </div>
        {clip.category && (
          <div>
            <label className="section-label">Category</label>
            <div className="readonly">{clip.category}</div>
          </div>
        )}
      </section>

      <section className="detail-section">
        <label className="section-label">Tags</label>
        <TagEditor
          tags={clip.tags}
          suggestions={allTags}
          onChange={(tags) => onChange({ tags })}
        />
      </section>

      {related.length > 0 && (
        <section className="detail-section">
          <label className="section-label">Related</label>
          <div className="related-list">
            {related.map((r) => (
              <div key={r.id} className="related-item">
                <div className="related-excerpt">
                  {r.content.slice(0, 100)}…
                </div>
                <div className="related-meta">
                  {r.tags
                    .slice(0, 3)
                    .map((t) => `#${t}`)
                    .join(" ")}
                </div>
              </div>
            ))}
          </div>
        </section>
      )}
    </div>
  );
}
