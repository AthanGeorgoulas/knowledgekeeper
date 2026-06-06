import { useState } from "react";

interface Props {
  tags: string[];
  suggestions: string[];
  onChange: (tags: string[]) => void;
}

export function TagEditor({ tags, suggestions, onChange }: Props) {
  const [input, setInput] = useState("");
  const lower = tags.map((t) => t.toLowerCase());

  const commit = (raw: string) => {
    const t = raw.trim().replace(/^#/, "").toLowerCase();
    if (!t) return;
    if (lower.includes(t)) return;
    onChange([...tags, t]);
    setInput("");
  };

  const remove = (t: string) => {
    onChange(tags.filter((x) => x !== t));
  };

  const filtered = suggestions
    .filter(
      (s) =>
        s.toLowerCase().includes(input.toLowerCase()) &&
        !lower.includes(s.toLowerCase())
    )
    .slice(0, 6);

  return (
    <div className="tag-editor">
      <div className="tag-row">
        {tags.map((t) => (
          <span key={t} className="tag-chip removable">
            #{t}
            <button onClick={() => remove(t)} title="Remove">×</button>
          </span>
        ))}
        <input
          value={input}
          placeholder="add tag…"
          onChange={(e) => setInput(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" || e.key === ",") {
              e.preventDefault();
              commit(input);
            } else if (e.key === "Backspace" && !input && tags.length) {
              remove(tags[tags.length - 1]);
            }
          }}
        />
      </div>
      {input && filtered.length > 0 && (
        <div className="tag-suggestions">
          {filtered.map((s) => (
            <button key={s} onClick={() => commit(s)} className="tag-suggestion">
              #{s}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
