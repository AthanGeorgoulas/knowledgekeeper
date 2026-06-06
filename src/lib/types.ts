export interface Notebook {
  id: number;
  name: string;
  color: string | null;
  created_at: number;
  clip_count: number;
}

export interface Clip {
  id: number;
  title: string | null;
  content: string;
  summary: string | null;
  category: string | null;
  notes: string;
  source_type: string;
  source_app: string | null;
  source_url: string | null;
  source_title: string | null;
  notebook_id: number | null;
  notebook_name: string | null;
  tags: string[];
  created_at: number;
  updated_at: number;
}

export interface ClipFilter {
  notebook_id?: number | null;
  source_type?: string | null;
  tag?: string | null;
  query?: string | null;
  limit?: number;
  offset?: number;
}

export interface ClipUpdate {
  title?: string;
  content?: string;
  notes?: string;
  notebook_id?: number | null;
  tags?: string[];
  summary?: string;
  category?: string;
}

export interface CaptureToastEvent {
  id: number;
  source: string;
  excerpt: string;
  from_clipboard?: boolean;
}

export interface Settings {
  ollama_model: string;
  capture_shortcut: string;
}

export const SOURCE_LABELS: Record<string, string> = {
  claude: "Claude",
  chatgpt: "ChatGPT",
  notebooklm: "NotebookLM",
  gemini: "Gemini",
  pdf: "PDF",
  website: "Website",
  personal: "Personal",
  other: "Other",
};

export const SOURCE_COLORS: Record<string, string> = {
  claude: "#d97757",
  chatgpt: "#10a37f",
  notebooklm: "#4285f4",
  gemini: "#8e6cef",
  pdf: "#dc2626",
  website: "#64748b",
  personal: "#a855f7",
  other: "#94a3b8",
};
