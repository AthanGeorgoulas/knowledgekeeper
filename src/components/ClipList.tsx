import type { Clip } from "../lib/types";
import { ClipCard } from "./ClipCard";

interface Props {
  clips: Clip[];
  selectedId: number | null;
  onSelect: (id: number) => void;
  onOpen: (id: number) => void;
}

export function ClipList({ clips, selectedId, onSelect, onOpen }: Props) {
  if (clips.length === 0) {
    return (
      <div className="empty">
        <div className="empty-icon">◆</div>
        <h3>Nothing here yet</h3>
        <p>
          Copy text anywhere with <kbd>⌘</kbd><kbd>C</kbd>, then press{" "}
          <kbd>⌥</kbd><kbd>C</kbd> to save it here.
        </p>
      </div>
    );
  }

  return (
    <div className="clip-list">
      {clips.map((c) => (
        <ClipCard
          key={c.id}
          clip={c}
          selected={c.id === selectedId}
          onClick={() => onSelect(c.id)}
          onOpen={() => {
            onSelect(c.id);
            onOpen(c.id);
          }}
        />
      ))}
    </div>
  );
}
