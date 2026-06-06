import { useEffect, useState } from "react";
import ReactMarkdown from "react-markdown";
import { openUrl } from "@tauri-apps/plugin-opener";
import type { Clip } from "../lib/types";
import { SOURCE_COLORS, SOURCE_LABELS } from "../lib/types";
import { hostFromUrl, relativeTime } from "../lib/format";
import { api } from "../lib/api";

interface Props {
  clip: Clip;
  onClose: () => void;
}

/// Split the saved content into logical blocks. The capture/merge flow
/// joins same-topic clips with a blank line (`\n\n`); we treat each
/// such block as a bullet item so a 6-clip merged note renders as 6
/// distinct points instead of one wall of text.
function splitBlocks(content: string): string[] {
  return content
    .split(/\n{2,}/)
    .map((b) => b.trim())
    .filter((b) => b.length > 0);
}

export function ReaderModal({ clip, onClose }: Props) {
  const blocks = splitBlocks(clip.content);
  const isMulti = blocks.length > 1;

  const [question, setQuestion] = useState("");
  const [answer, setAnswer] = useState<string | null>(null);
  const [asking, setAsking] = useState(false);
  const [askErr, setAskErr] = useState<string | null>(null);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  const ask = async () => {
    const q = question.trim();
    if (!q || asking) return;
    setAsking(true);
    setAskErr(null);
    setAnswer(null);
    try {
      const a = await api.askClip(clip.id, q);
      setAnswer(a);
    } catch (e: unknown) {
      setAskErr(String(e));
    } finally {
      setAsking(false);
    }
  };

  const sourceColor = SOURCE_COLORS[clip.source_type] ?? "#94a3b8";
  const sourceLabel = SOURCE_LABELS[clip.source_type] ?? "Other";
  const host = hostFromUrl(clip.source_url);
  const headline = clip.title?.trim() || clip.summary?.trim() || "Untitled note";

  return (
    <div className="reader-backdrop" onClick={onClose}>
      <div className="reader-modal" onClick={(e) => e.stopPropagation()}>
        <header className="reader-head">
          <span
            className="source-badge"
            style={{ background: sourceColor + "22", color: sourceColor }}
          >
            {sourceLabel}
          </span>
          {clip.notebook_name && (
            <span className="notebook-chip">{clip.notebook_name}</span>
          )}
          <span className="muted small">· {relativeTime(clip.created_at)}</span>
          {isMulti && (
            <span className="muted small">· {blocks.length} entries merged</span>
          )}
          <div className="spacer" />
          <button className="ghost-btn" onClick={onClose} title="Close (Esc)">
            ✕
          </button>
        </header>

        <article className="reader-body">
          <h1 className="reader-title">{headline}</h1>

          {clip.source_url && (
            <button
              className="source-link reader-source"
              onClick={() => openUrl(clip.source_url!).catch(() => {})}
              title={clip.source_url}
            >
              {host ?? clip.source_url}
              {clip.source_title ? ` — ${clip.source_title}` : ""}
            </button>
          )}

          {clip.tags.length > 0 && (
            <div className="reader-tags">
              {clip.tags.map((t) => (
                <span key={t} className="tag-chip">#{t}</span>
              ))}
            </div>
          )}

          {isMulti ? (
            <ul className="reader-bullets">
              {blocks.map((b, i) => (
                <li key={i}>
                  <ReactMarkdown>{b}</ReactMarkdown>
                </li>
              ))}
            </ul>
          ) : (
            <div className="reader-prose">
              <ReactMarkdown>{clip.content}</ReactMarkdown>
            </div>
          )}

          {clip.notes.trim() && (
            <section className="reader-notes">
              <h3>My notes</h3>
              <ReactMarkdown>{clip.notes}</ReactMarkdown>
            </section>
          )}
        </article>

        <section className="reader-ask">
          <h3>Ask AI about this note</h3>
          <div className="ask-row">
            <input
              type="text"
              value={question}
              placeholder="e.g. summarise the key point, or what does X mean here?"
              onChange={(e) => setQuestion(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter" && !e.shiftKey) {
                  e.preventDefault();
                  ask();
                }
              }}
              disabled={asking}
            />
            <button className="primary-btn" onClick={ask} disabled={asking || !question.trim()}>
              {asking ? "Thinking…" : "Ask"}
            </button>
          </div>
          {askErr && <div className="ask-error">{askErr}</div>}
          {answer && (
            <div className="ask-answer">
              <ReactMarkdown>{answer}</ReactMarkdown>
            </div>
          )}
        </section>
      </div>
    </div>
  );
}
