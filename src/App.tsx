import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api } from "./lib/api";
import type {
  CaptureToastEvent,
  Clip,
  ClipFilter,
  Notebook,
  Settings,
} from "./lib/types";
import { Sidebar } from "./components/Sidebar";
import { ClipList } from "./components/ClipList";
import { ClipDetail } from "./components/ClipDetail";
import { SearchBar } from "./components/SearchBar";
import { CaptureToast } from "./components/CaptureToast";
import { SettingsPanel } from "./components/Settings";
import { ReaderModal } from "./components/ReaderModal";

type NotebookSelection =
  | { kind: "all" }
  | { kind: "notebook"; id: number };

export default function App() {
  const [notebooks, setNotebooks] = useState<Notebook[]>([]);
  const [tags, setTags] = useState<string[]>([]);
  const [clips, setClips] = useState<Clip[]>([]);
  const [selectedClipId, setSelectedClipId] = useState<number | null>(null);
  const [selection, setSelection] = useState<NotebookSelection>({ kind: "all" });
  const [sourceFilter, setSourceFilter] = useState<string | null>(null);
  const [tagFilter, setTagFilter] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [toast, setToast] = useState<CaptureToastEvent | null>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [readerOpen, setReaderOpen] = useState(false);
  const [settings, setSettings] = useState<Settings | null>(null);
  const [ollamaUp, setOllamaUp] = useState<boolean | null>(null);

  const filter: ClipFilter = useMemo(
    () => ({
      notebook_id: selection.kind === "notebook" ? selection.id : null,
      source_type: sourceFilter,
      tag: tagFilter,
      query: query.trim() ? query.trim() : null,
      limit: 300,
    }),
    [selection, sourceFilter, tagFilter, query]
  );

  const refreshAll = useCallback(async () => {
    const [nbs, ts, cls] = await Promise.all([
      api.listNotebooks(),
      api.listTags(),
      api.listClips(filter),
    ]);
    setNotebooks(nbs);
    setTags(ts);
    setClips(cls);
  }, [filter]);

  const refreshClips = useCallback(async () => {
    setClips(await api.listClips(filter));
  }, [filter]);

  // Initial load + settings + ollama check.
  useEffect(() => {
    refreshAll();
    api.getSettings().then(setSettings).catch(() => {});
    api.ollamaPing().then(setOllamaUp).catch(() => setOllamaUp(false));
    const t = setInterval(() => {
      api.ollamaPing().then(setOllamaUp).catch(() => setOllamaUp(false));
    }, 30_000);
    return () => clearInterval(t);
  }, []); // eslint-disable-line react-hooks/exhaustive-deps

  // Refresh when filter changes.
  useEffect(() => {
    refreshClips();
  }, [filter, refreshClips]);

  // Listen for capture events from the backend.
  const toastTimer = useRef<number | null>(null);
  useEffect(() => {
    const unlistenSaved = listen<CaptureToastEvent>("clip-saved", (e) => {
      setToast(e.payload);
      if (toastTimer.current) window.clearTimeout(toastTimer.current);
      toastTimer.current = window.setTimeout(() => setToast(null), 3500);
      refreshAll();
      setSelectedClipId(e.payload.id);
    });
    const unlistenUpdated = listen<number>("clip-updated", () => {
      refreshAll();
    });
    const unlistenDeleted = listen<number>("clip-deleted", (e) => {
      // Backend merged this clip into another — drop the selection
      // if it was pointing at the now-gone id, then refresh.
      setSelectedClipId((prev) => (prev === e.payload ? null : prev));
      refreshAll();
    });
    const unlistenEmpty = listen("capture-empty", () => {
      setToast({ id: 0, source: "—", excerpt: "No text selected" });
      if (toastTimer.current) window.clearTimeout(toastTimer.current);
      toastTimer.current = window.setTimeout(() => setToast(null), 2000);
    });
    return () => {
      unlistenSaved.then((f) => f());
      unlistenUpdated.then((f) => f());
      unlistenDeleted.then((f) => f());
      unlistenEmpty.then((f) => f());
    };
  }, [refreshAll]);

  const selectedClip = useMemo(
    () => clips.find((c) => c.id === selectedClipId) ?? null,
    [clips, selectedClipId]
  );

  const handleClipChange = useCallback(
    async (id: number) => {
      const fresh = await api.getClip(id);
      if (fresh) {
        setClips((prev) => prev.map((c) => (c.id === id ? fresh : c)));
      }
      const nbs = await api.listNotebooks();
      setNotebooks(nbs);
      const ts = await api.listTags();
      setTags(ts);
    },
    []
  );

  const handleDelete = useCallback(
    async (id: number) => {
      await api.deleteClip(id);
      if (selectedClipId === id) setSelectedClipId(null);
      refreshAll();
    },
    [selectedClipId, refreshAll]
  );

  const handleNewNote = useCallback(async () => {
    const content = window.prompt("Quick note:");
    if (!content || !content.trim()) return;
    const id = await api.createClip(content.trim());
    setSelectedClipId(id);
    refreshAll();
  }, [refreshAll]);

  return (
    <div className="app">
      <Sidebar
        notebooks={notebooks}
        tags={tags}
        selection={selection}
        onSelectionChange={setSelection}
        sourceFilter={sourceFilter}
        onSourceFilterChange={setSourceFilter}
        tagFilter={tagFilter}
        onTagFilterChange={setTagFilter}
        onCreateNotebook={async (name) => {
          await api.createNotebook(name);
          refreshAll();
        }}
        onOpenSettings={() => setSettingsOpen(true)}
        ollamaUp={ollamaUp}
      />

      <main className="main">
        <SearchBar
          value={query}
          onChange={setQuery}
          onNewNote={handleNewNote}
        />
        <ClipList
          clips={clips}
          selectedId={selectedClipId}
          onSelect={setSelectedClipId}
          onOpen={(id) => {
            setSelectedClipId(id);
            setReaderOpen(true);
          }}
        />
      </main>

      <aside className="detail">
        <ClipDetail
          clip={selectedClip}
          notebooks={notebooks}
          allTags={tags}
          onChange={(patch) => {
            if (!selectedClip) return Promise.resolve();
            return api.updateClip(selectedClip.id, patch).then(async () => {
              await handleClipChange(selectedClip.id);
            });
          }}
          onDelete={() => selectedClip && handleDelete(selectedClip.id)}
          onReenqueueAi={() =>
            selectedClip && api.reenqueueAi(selectedClip.id)
          }
          onOpenReader={() => selectedClip && setReaderOpen(true)}
        />
      </aside>

      {readerOpen && selectedClip && (
        <ReaderModal clip={selectedClip} onClose={() => setReaderOpen(false)} />
      )}

      {toast && <CaptureToast event={toast} />}
      {settingsOpen && settings && (
        <SettingsPanel
          settings={settings}
          ollamaUp={ollamaUp}
          onSave={async (m) => {
            await api.setOllamaModel(m);
            setSettings({ ...settings, ollama_model: m });
          }}
          onClose={() => setSettingsOpen(false)}
        />
      )}
    </div>
  );
}
