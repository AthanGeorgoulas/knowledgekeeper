import { useState } from "react";
import type { Notebook } from "../lib/types";
import { SOURCE_LABELS } from "../lib/types";
import logoUrl from "../assets/logo.png";

type Selection = { kind: "all" } | { kind: "notebook"; id: number };

interface Props {
  notebooks: Notebook[];
  tags: string[];
  selection: Selection;
  onSelectionChange: (s: Selection) => void;
  sourceFilter: string | null;
  onSourceFilterChange: (s: string | null) => void;
  tagFilter: string | null;
  onTagFilterChange: (t: string | null) => void;
  onCreateNotebook: (name: string) => Promise<void> | void;
  onOpenSettings: () => void;
  ollamaUp: boolean | null;
}

export function Sidebar(props: Props) {
  const [adding, setAdding] = useState(false);
  const [newName, setNewName] = useState("");

  const totalClips = props.notebooks.reduce((s, n) => s + n.clip_count, 0);

  return (
    <nav className="sidebar">
      <div className="brand">
        <img className="brand-logo" src={logoUrl} alt="KnowledgeKeeper" />
        <div className="brand-text">KnowledgeKeeper</div>
      </div>

      <section className="nav-section">
        <button
          className={
            "nav-item " + (props.selection.kind === "all" ? "active" : "")
          }
          onClick={() => props.onSelectionChange({ kind: "all" })}
        >
          <span className="nav-label">All Clips</span>
          <span className="nav-count">{totalClips}</span>
        </button>
      </section>

      <section className="nav-section">
        <header className="nav-header">
          <span>Notebooks</span>
          <button
            className="ghost-btn"
            title="New notebook"
            onClick={() => setAdding(true)}
          >
            +
          </button>
        </header>

        {props.notebooks.map((nb) => (
          <button
            key={nb.id}
            className={
              "nav-item " +
              (props.selection.kind === "notebook" &&
              props.selection.id === nb.id
                ? "active"
                : "")
            }
            onClick={() =>
              props.onSelectionChange({ kind: "notebook", id: nb.id })
            }
          >
            <span
              className="nav-dot"
              style={{ background: nb.color ?? "#94a3b8" }}
            />
            <span className="nav-label">{nb.name}</span>
            <span className="nav-count">{nb.clip_count}</span>
          </button>
        ))}

        {adding && (
          <form
            className="nav-add"
            onSubmit={async (e) => {
              e.preventDefault();
              const name = newName.trim();
              if (!name) {
                setAdding(false);
                return;
              }
              await props.onCreateNotebook(name);
              setNewName("");
              setAdding(false);
            }}
          >
            <input
              autoFocus
              value={newName}
              placeholder="Notebook name"
              onChange={(e) => setNewName(e.target.value)}
              onBlur={() => {
                if (!newName.trim()) setAdding(false);
              }}
            />
          </form>
        )}
      </section>

      <section className="nav-section">
        <header className="nav-header">
          <span>Filters</span>
          {(props.sourceFilter || props.tagFilter) && (
            <button
              className="ghost-btn"
              onClick={() => {
                props.onSourceFilterChange(null);
                props.onTagFilterChange(null);
              }}
            >
              clear
            </button>
          )}
        </header>

        <label className="filter-row">
          <span>Source</span>
          <select
            value={props.sourceFilter ?? ""}
            onChange={(e) =>
              props.onSourceFilterChange(e.target.value || null)
            }
          >
            <option value="">Any</option>
            {Object.entries(SOURCE_LABELS).map(([code, label]) => (
              <option key={code} value={code}>
                {label}
              </option>
            ))}
          </select>
        </label>

        <label className="filter-row">
          <span>Tag</span>
          <select
            value={props.tagFilter ?? ""}
            onChange={(e) => props.onTagFilterChange(e.target.value || null)}
          >
            <option value="">Any</option>
            {props.tags.map((t) => (
              <option key={t} value={t}>
                {t}
              </option>
            ))}
          </select>
        </label>
      </section>

      <div className="sidebar-foot">
        <div
          className={"status-pill " + (props.ollamaUp ? "ok" : "warn")}
          title={
            props.ollamaUp
              ? "Ollama reachable"
              : "Ollama not reachable — run `ollama serve`"
          }
        >
          <span className="status-dot" />
          AI {props.ollamaUp ? "online" : "offline"}
        </div>
        <button className="ghost-btn" onClick={props.onOpenSettings}>
          Settings
        </button>
      </div>
    </nav>
  );
}
