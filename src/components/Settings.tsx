import { useState } from "react";
import type { Settings } from "../lib/types";

interface Props {
  settings: Settings;
  ollamaUp: boolean | null;
  onSave: (model: string) => Promise<void> | void;
  onClose: () => void;
}

export function SettingsPanel({ settings, ollamaUp, onSave, onClose }: Props) {
  const [model, setModel] = useState(settings.ollama_model);

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal" onClick={(e) => e.stopPropagation()}>
        <header className="modal-head">
          <h2>Settings</h2>
          <button className="ghost-btn" onClick={onClose}>×</button>
        </header>

        <section className="modal-section">
          <h3>Capture shortcut</h3>
          <code>{settings.capture_shortcut}</code>
          <p className="muted small">
            macOS only. Requires Accessibility permission for the simulated ⌘C,
            and Automation permission for browser tab inspection.
          </p>
        </section>

        <section className="modal-section">
          <h3>AI model (Ollama)</h3>
          <div className="row gap">
            <input
              value={model}
              onChange={(e) => setModel(e.target.value)}
              placeholder="llama3.1:8b"
            />
            <button
              className="primary-btn"
              onClick={() => onSave(model.trim() || "llama3.1:8b")}
            >
              Save
            </button>
          </div>
          <p className="muted small">
            Status: {ollamaUp ? "✓ reachable" : "× unreachable"}.{" "}
            {ollamaUp
              ? null
              : "Start the daemon with `ollama serve` and pull a model with `ollama pull llama3.1:8b`."}
          </p>
        </section>

        <section className="modal-section">
          <h3>Permissions</h3>
          <p className="muted small">
            On first capture, macOS will prompt for Accessibility and
            Automation permissions. If you miss the prompt, grant them under{" "}
            <em>System Settings → Privacy & Security</em>.
          </p>
        </section>
      </div>
    </div>
  );
}
