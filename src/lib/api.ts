import { invoke } from "@tauri-apps/api/core";
import type {
  Clip,
  ClipFilter,
  ClipUpdate,
  Notebook,
  Settings,
} from "./types";

export const api = {
  listNotebooks: () => invoke<Notebook[]>("list_notebooks"),
  createNotebook: (name: string, color?: string) =>
    invoke<number>("create_notebook", { name, color }),
  renameNotebook: (id: number, name: string) =>
    invoke<void>("rename_notebook", { id, name }),
  deleteNotebook: (id: number) => invoke<void>("delete_notebook", { id }),

  listClips: (filter?: ClipFilter) =>
    invoke<Clip[]>("list_clips", { filter: filter ?? null }),
  getClip: (id: number) => invoke<Clip | null>("get_clip", { id }),
  createClip: (content: string, notebookId?: number) =>
    invoke<number>("create_clip", { content, notebookId: notebookId ?? null }),
  updateClip: (id: number, patch: ClipUpdate) =>
    invoke<Clip>("update_clip", { id, patch }),
  deleteClip: (id: number) => invoke<void>("delete_clip", { id }),
  moveClip: (id: number, notebookId: number | null) =>
    invoke<void>("move_clip", { id, notebookId }),

  listTags: () => invoke<string[]>("list_tags"),
  relatedClips: (id: number, limit?: number) =>
    invoke<Clip[]>("related_clips", { id, limit: limit ?? 5 }),

  reenqueueAi: (id: number) => invoke<void>("reenqueue_ai", { id }),
  captureNow: () => invoke<number | null>("capture_now"),

  openMainWindow: () => invoke<void>("open_main_window"),
  openAccessibilitySettings: () =>
    invoke<void>("open_accessibility_settings"),

  ollamaPing: () => invoke<boolean>("ollama_ping"),
  askClip: (id: number, question: string) =>
    invoke<string>("ask_clip", { id, question }),
  getSettings: () => invoke<Settings>("get_settings"),
  setOllamaModel: (model: string) =>
    invoke<void>("set_ollama_model", { model }),
};
