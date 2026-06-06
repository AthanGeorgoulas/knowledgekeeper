use crate::ai;
use crate::capture;
use crate::capture::CaptureOutcome;
use crate::db;
use crate::models::{Clip, ClipFilter, ClipUpdate, Notebook};
use crate::source;
use crate::state::AppState;
use std::process::Command;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};

/// Helper: convert anyhow::Error into a String for Tauri serialization.
fn err<E: std::fmt::Display>(e: E) -> String {
    format!("{e}")
}

#[tauri::command]
pub fn list_notebooks(state: State<'_, Arc<AppState>>) -> Result<Vec<Notebook>, String> {
    let conn = state.db.lock();
    db::list_notebooks(&conn).map_err(err)
}

#[tauri::command]
pub fn create_notebook(
    state: State<'_, Arc<AppState>>,
    name: String,
    color: Option<String>,
) -> Result<i64, String> {
    let conn = state.db.lock();
    db::create_notebook(&conn, &name, color.as_deref()).map_err(err)
}

#[tauri::command]
pub fn rename_notebook(state: State<'_, Arc<AppState>>, id: i64, name: String) -> Result<(), String> {
    let conn = state.db.lock();
    db::rename_notebook(&conn, id, &name).map_err(err)
}

#[tauri::command]
pub fn delete_notebook(state: State<'_, Arc<AppState>>, id: i64) -> Result<(), String> {
    let conn = state.db.lock();
    db::delete_notebook(&conn, id).map_err(err)
}

#[tauri::command]
pub fn list_clips(
    state: State<'_, Arc<AppState>>,
    filter: Option<ClipFilter>,
) -> Result<Vec<Clip>, String> {
    let conn = state.db.lock();
    db::list_clips(&conn, &filter.unwrap_or_default()).map_err(err)
}

#[tauri::command]
pub fn get_clip(state: State<'_, Arc<AppState>>, id: i64) -> Result<Option<Clip>, String> {
    let conn = state.db.lock();
    db::get_clip(&conn, id).map_err(err)
}

#[tauri::command]
pub fn create_clip(
    state: State<'_, Arc<AppState>>,
    content: String,
    notebook_id: Option<i64>,
) -> Result<i64, String> {
    let mut conn = state.db.lock();
    db::insert_clip(
        &mut conn,
        &content,
        "personal",
        None,
        None,
        None,
        notebook_id,
    )
    .map_err(err)
}

#[tauri::command]
pub fn update_clip(
    state: State<'_, Arc<AppState>>,
    id: i64,
    patch: ClipUpdate,
) -> Result<Clip, String> {
    {
        let mut conn = state.db.lock();
        if let Some(title) = &patch.title {
            db::update_clip_title(&conn, id, Some(title.as_str())).map_err(err)?;
        }
        if let Some(content) = &patch.content {
            db::update_clip_content(&mut conn, id, content).map_err(err)?;
        }
        if let Some(notes) = &patch.notes {
            db::update_clip_notes(&mut conn, id, notes).map_err(err)?;
        }
        if let Some(nb) = patch.notebook_id {
            db::update_clip_notebook(&conn, id, Some(nb)).map_err(err)?;
        }
        if let Some(tags) = &patch.tags {
            db::set_clip_tags(&mut conn, id, tags).map_err(err)?;
        }
        if patch.summary.is_some() || patch.category.is_some() {
            db::update_clip_ai(
                &mut conn,
                id,
                patch.summary.as_deref(),
                patch.category.as_deref(),
            )
            .map_err(err)?;
        }
    }
    let conn = state.db.lock();
    db::get_clip(&conn, id).map_err(err)?.ok_or_else(|| "clip vanished".to_string())
}

#[tauri::command]
pub fn delete_clip(state: State<'_, Arc<AppState>>, id: i64) -> Result<(), String> {
    let mut conn = state.db.lock();
    db::delete_clip(&mut conn, id).map_err(err)
}

#[tauri::command]
pub fn move_clip(
    state: State<'_, Arc<AppState>>,
    id: i64,
    notebook_id: Option<i64>,
) -> Result<(), String> {
    let conn = state.db.lock();
    db::update_clip_notebook(&conn, id, notebook_id).map_err(err)
}

#[tauri::command]
pub fn list_tags(state: State<'_, Arc<AppState>>) -> Result<Vec<String>, String> {
    let conn = state.db.lock();
    db::list_tags(&conn).map_err(err)
}

#[tauri::command]
pub fn related_clips(
    state: State<'_, Arc<AppState>>,
    id: i64,
    limit: Option<u32>,
) -> Result<Vec<Clip>, String> {
    let conn = state.db.lock();
    db::related_clips(&conn, id, limit.unwrap_or(5)).map_err(err)
}

#[tauri::command]
pub fn reenqueue_ai(state: State<'_, Arc<AppState>>, id: i64) -> Result<(), String> {
    let conn = state.db.lock();
    db::enqueue_ai_job(&conn, id).map_err(err)
}

#[tauri::command]
pub fn open_main_window(app: AppHandle) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.set_focus();
    }
    Ok(())
}

#[tauri::command]
pub async fn ollama_ping() -> bool {
    ai::ping().await
}

/// Answer a free-form question grounded on a single clip's content.
/// Used by the Reader's "Ask AI" panel.
#[tauri::command]
pub async fn ask_clip(
    state: State<'_, Arc<AppState>>,
    id: i64,
    question: String,
) -> Result<String, String> {
    let (model, title, content, notes) = {
        let conn = state.db.lock();
        let clip = db::get_clip(&conn, id)
            .map_err(err)?
            .ok_or_else(|| "clip not found".to_string())?;
        (
            state.ollama_model.read().clone(),
            clip.title,
            clip.content,
            clip.notes,
        )
    };
    let q = question.trim();
    if q.is_empty() {
        return Err("empty question".to_string());
    }
    ai::ask_about_clip(&model, title.as_deref(), &content, &notes, q)
        .await
        .map_err(err)
}

#[tauri::command]
pub fn get_settings(state: State<'_, Arc<AppState>>) -> Result<serde_json::Value, String> {
    let conn = state.db.lock();
    let model = state.ollama_model.read().clone();
    let shortcut = db::get_setting(&conn, "capture_shortcut")
        .map_err(err)?
        .unwrap_or_else(|| "Control+V".to_string());
    Ok(serde_json::json!({
        "ollama_model": model,
        "capture_shortcut": shortcut,
    }))
}

#[tauri::command]
pub fn set_ollama_model(state: State<'_, Arc<AppState>>, model: String) -> Result<(), String> {
    let conn = state.db.lock();
    db::set_setting(&conn, "ollama_model", &model).map_err(err)?;
    *state.ollama_model.write() = model;
    Ok(())
}

/// Capture (⌃⇧C): read whatever the user already copied with ⌘C and
/// store it as a new clip. The AI worker will then potentially merge
/// it with a recent same-topic clip.
#[tauri::command]
pub fn capture_now(app: AppHandle, state: State<'_, Arc<AppState>>) -> Result<Option<i64>, String> {
    let outcome = capture::capture_selection().map_err(err)?;
    let (text, ctx, from_existing) = match outcome {
        CaptureOutcome::Selected {
            text,
            ctx,
            from_existing_clipboard,
        } => (text, ctx, from_existing_clipboard),
        CaptureOutcome::NoSelection(_) => {
            let _ = app.emit("capture-empty", ());
            return Ok(None);
        }
    };
    let trimmed = text.trim();
    if trimmed.is_empty() {
        let _ = app.emit("capture-empty", ());
        return Ok(None);
    }
    let source_code = source::classify(&ctx);
    let clip_id = {
        let mut conn = state.db.lock();
        db::insert_clip(
            &mut conn,
            trimmed,
            source_code,
            ctx.app_name.as_deref(),
            ctx.url.as_deref(),
            ctx.title.as_deref(),
            None,
        )
        .map_err(err)?
    };
    let _ = app.emit(
        "clip-saved",
        serde_json::json!({
            "id": clip_id,
            "source": source::label(source_code),
            "excerpt": trimmed.chars().take(120).collect::<String>(),
            "from_clipboard": from_existing,
        }),
    );
    Ok(Some(clip_id))
}

/// Open System Settings on the Accessibility pane so the user can
/// grant KnowledgeKeeper permission to synthesise keystrokes.
#[tauri::command]
pub fn open_accessibility_settings() -> Result<(), String> {
    let _ = Command::new("open")
        .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")
        .status()
        .map_err(err)?;
    Ok(())
}
