interface Props {
  value: string;
  onChange: (v: string) => void;
  onNewNote: () => void;
}

export function SearchBar(p: Props) {
  return (
    <header className="searchbar">
      <div className="search-input">
        <span className="search-icon">⌕</span>
        <input
          value={p.value}
          onChange={(e) => p.onChange(e.target.value)}
          placeholder="Search clips, notes, tags…"
          spellCheck={false}
        />
        {p.value && (
          <button className="ghost-btn" onClick={() => p.onChange("")}>
            ×
          </button>
        )}
      </div>
      <div className="search-actions">
        <button className="ghost-btn" onClick={p.onNewNote} title="New note">
          + Note
        </button>
      </div>
    </header>
  );
}
