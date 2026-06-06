use crate::db;
use crate::models::AiSuggestion;
use crate::state::AppState;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

pub const DEFAULT_MODEL: &str = "llama3.1:8b";
const OLLAMA_URL: &str = "http://127.0.0.1:11434";

/// Merge window for same-topic captures. When the AI assigns the same
/// category to two clips created within this window, the newer one is
/// folded into the older one with a blank-line separator instead of
/// remaining a separate entry. 60 minutes covers a typical research
/// session without crossing into unrelated topics later in the day.
const MERGE_WINDOW_MS: i64 = 60 * 60 * 1000;

#[derive(Serialize)]
struct OllamaRequest<'a> {
    model: &'a str,
    prompt: String,
    stream: bool,
    format: &'a str, // "json"
    options: OllamaOptions,
}

#[derive(Serialize)]
struct OllamaOptions {
    temperature: f32,
    num_predict: i32,
}

#[derive(Deserialize)]
struct OllamaResponse {
    response: String,
}

/// Build the prompt sent to Ollama. Asks for a strict JSON object.
fn build_prompt(
    content: &str,
    notebooks: &[String],
    existing_tags: &[String],
    recent_categories: &[String],
) -> String {
    let truncated: String = content.chars().take(2000).collect();
    let nb_list = notebooks.join(", ");
    let tag_list = existing_tags.iter().take(40).cloned().collect::<Vec<_>>().join(", ");
    let cat_list = recent_categories.join(", ");
    format!(
        r#"You are an assistant that organizes knowledge clips for a personal note system.

Given the clip below, return a JSON object with these EXACT keys:
- "title": a short descriptive title (3-8 words, max 60 chars). Title-case. No trailing punctuation.
- "summary": one concise sentence (max 140 chars) capturing the essence
- "category": one short topical category (1-3 words). STRONGLY PREFER reusing a category from the "Recent categories" list below if the clip belongs to the same broad topic. Only invent a new category if the clip is clearly about a different subject.
- "tags": array of 3-5 short lowercase tags (single or hyphenated words)
- "notebook": pick ONE name from the existing notebooks list, OR propose a new short notebook name (1-2 words) if none fit

Recent categories (REUSE these when topically related): [{cat_list}]
Existing notebooks: [{nb_list}]
Existing tags (reuse when relevant): [{tag_list}]

Clip:
"""
{truncated}
"""

Respond with ONLY the JSON object, no prose."#
    )
}

pub async fn suggest(
    model: &str,
    content: &str,
    notebooks: &[String],
    existing_tags: &[String],
    recent_categories: &[String],
) -> Result<AiSuggestion> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(90))
        .build()?;

    let req = OllamaRequest {
        model,
        prompt: build_prompt(content, notebooks, existing_tags, recent_categories),
        stream: false,
        format: "json",
        options: OllamaOptions {
            temperature: 0.2,
            num_predict: 400,
        },
    };

    let resp = client
        .post(format!("{OLLAMA_URL}/api/generate"))
        .json(&req)
        .send()
        .await
        .context("ollama request failed (is `ollama serve` running?)")?;

    if !resp.status().is_success() {
        anyhow::bail!("ollama HTTP {}: {}", resp.status(), resp.text().await.unwrap_or_default());
    }

    let body: OllamaResponse = resp.json().await.context("invalid ollama json")?;
    let suggestion: AiSuggestion =
        serde_json::from_str(&body.response).context(format!("invalid suggestion JSON: {}", body.response))?;
    Ok(suggestion)
}

/// Free-form Ollama call grounded on a single clip's content + notes.
/// Returns the model's plain-text answer. Used by `ask_clip`.
pub async fn ask_about_clip(
    model: &str,
    clip_title: Option<&str>,
    clip_content: &str,
    user_notes: &str,
    question: &str,
) -> Result<String> {
    #[derive(Serialize)]
    struct PlainReq<'a> {
        model: &'a str,
        prompt: String,
        stream: bool,
        options: OllamaOptions,
    }

    let title_line = clip_title
        .map(|t| format!("Title: {t}\n"))
        .unwrap_or_default();
    let notes_block = if user_notes.trim().is_empty() {
        String::new()
    } else {
        format!("\nUser's personal notes on this clip:\n\"\"\"\n{}\n\"\"\"\n", user_notes.trim())
    };
    let truncated: String = clip_content.chars().take(6000).collect();
    let prompt = format!(
        r#"You are answering a question about ONE knowledge clip the user saved.
Ground your answer in the clip's content. If the clip doesn't contain enough information, say so briefly instead of inventing facts. Keep the answer concise and useful for study. Use short paragraphs or bullets when helpful.

{title_line}Clip content:
"""
{truncated}
"""
{notes_block}
Question: {question}

Answer:"#
    );

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(120))
        .build()?;
    let req = PlainReq {
        model,
        prompt,
        stream: false,
        options: OllamaOptions {
            temperature: 0.3,
            num_predict: 800,
        },
    };
    let resp = client
        .post(format!("{OLLAMA_URL}/api/generate"))
        .json(&req)
        .send()
        .await
        .context("ollama request failed (is Ollama running?)")?;
    if !resp.status().is_success() {
        anyhow::bail!("ollama HTTP {}: {}", resp.status(), resp.text().await.unwrap_or_default());
    }
    let body: OllamaResponse = resp.json().await.context("invalid ollama json")?;
    Ok(body.response.trim().to_string())
}

/// Check if the Ollama daemon is reachable.
pub async fn ping() -> bool {
    let client = match reqwest::Client::builder()
        .timeout(Duration::from_secs(2))
        .build()
    {
        Ok(c) => c,
        Err(_) => return false,
    };
    client
        .get(format!("{OLLAMA_URL}/api/tags"))
        .send()
        .await
        .map(|r| r.status().is_success())
        .unwrap_or(false)
}

/// Background worker that drains pending AI jobs from SQLite.
pub fn spawn_worker(app: AppHandle, state: Arc<AppState>) {
    tauri::async_runtime::spawn(async move {
        log::info!("AI worker started");
        loop {
            // Poll every 2s.
            tokio::time::sleep(Duration::from_secs(2)).await;

            // Pull a batch of pending jobs.
            let jobs = {
                let conn = state.db.lock();
                db::pending_ai_jobs(&conn, 4).unwrap_or_default()
            };

            for (job_id, clip_id) in jobs {
                let model = state.ollama_model.read().clone();

                // Snapshot inputs.
                let (content, notebooks, tags, recent_cats) = {
                    let conn = state.db.lock();
                    let clip = match db::get_clip(&conn, clip_id).ok().flatten() {
                        Some(c) => c,
                        None => {
                            let _ = db::mark_ai_job(&conn, job_id, "skipped", Some("clip missing"));
                            continue;
                        }
                    };
                    let nbs: Vec<String> = db::list_notebooks(&conn)
                        .unwrap_or_default()
                        .into_iter()
                        .map(|n| n.name)
                        .collect();
                    let tags = db::list_tags(&conn).unwrap_or_default();
                    let cats = db::recent_categories(&conn, MERGE_WINDOW_MS, 20)
                        .unwrap_or_default();
                    (clip.content, nbs, tags, cats)
                };

                match suggest(&model, &content, &notebooks, &tags, &recent_cats).await {
                    Ok(s) => {
                        let mut conn = state.db.lock();

                        // Look for a recent clip with the same category and
                        // fold this one into it, separated by a blank line.
                        let merge_target = if s.category.trim().is_empty() {
                            None
                        } else {
                            db::find_recent_clip_by_category(
                                &conn,
                                s.category.trim(),
                                clip_id,
                                MERGE_WINDOW_MS,
                            )
                            .unwrap_or(None)
                        };

                        if let Some(target_id) = merge_target {
                            log::info!(
                                "merging clip #{clip_id} into #{target_id} (category={})",
                                s.category
                            );
                            let _ = db::append_clip_content(&mut conn, target_id, &content);

                            // Union of existing + suggested tags on the target.
                            let existing: BTreeSet<String> =
                                db::tags_for_clip(&conn, target_id)
                                    .unwrap_or_default()
                                    .into_iter()
                                    .collect();
                            let mut merged: BTreeSet<String> = existing;
                            for t in &s.tags {
                                let t = t.trim();
                                if !t.is_empty() {
                                    merged.insert(t.to_string());
                                }
                            }
                            let merged_vec: Vec<String> = merged.into_iter().collect();
                            let _ = db::set_clip_tags(&mut conn, target_id, &merged_vec);

                            // Drop the duplicate clip and close out its job.
                            let _ = db::delete_clip(&mut conn, clip_id);
                            let _ = db::mark_ai_job(&conn, job_id, "merged", None);
                            drop(conn);
                            let _ = app.emit("clip-updated", target_id);
                            let _ = app.emit("clip-deleted", clip_id);
                            continue;
                        }

                        // No merge candidate — apply the AI suggestion to
                        // this clip as a standalone entry.
                        let _ = db::update_clip_ai(
                            &mut conn,
                            clip_id,
                            Some(&s.summary),
                            Some(&s.category),
                        );
                        let _ = db::set_title_if_empty(&conn, clip_id, &s.title);
                        let _ = db::set_clip_tags(&mut conn, clip_id, &s.tags);
                        if let Some(nb_name) = s.notebook.as_deref().filter(|n| !n.trim().is_empty()) {
                            let nb_id = db::create_notebook(&conn, nb_name, None)
                                .or_else(|_| db::find_notebook_by_name(&conn, nb_name).map(|o| o.unwrap_or(0)))
                                .unwrap_or(0);
                            if nb_id > 0 {
                                let _ = db::update_clip_notebook(&conn, clip_id, Some(nb_id));
                            }
                        }
                        let _ = db::mark_ai_job(&conn, job_id, "done", None);
                        drop(conn);
                        let _ = app.emit("clip-updated", clip_id);
                    }
                    Err(e) => {
                        log::warn!("AI job {job_id} failed: {e:#}");
                        let conn = state.db.lock();
                        let _ = db::mark_ai_job(&conn, job_id, "error", Some(&format!("{e:#}")));
                    }
                }
            }
        }
    });
}
