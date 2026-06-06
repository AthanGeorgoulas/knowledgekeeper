use crate::models::CaptureContext;

/// Stable, lowercase identifier for the originating source.
pub fn classify(ctx: &CaptureContext) -> &'static str {
    let app = ctx.app_name.as_deref().unwrap_or("").to_ascii_lowercase();
    let bid = ctx.bundle_id.as_deref().unwrap_or("").to_ascii_lowercase();
    let url = ctx.url.as_deref().unwrap_or("").to_ascii_lowercase();
    let title = ctx.title.as_deref().unwrap_or("").to_ascii_lowercase();

    // URL signals win over app signals (more specific).
    if url.contains("claude.ai") {
        return "claude";
    }
    if url.contains("chat.openai.com") || url.contains("chatgpt.com") {
        return "chatgpt";
    }
    if url.contains("notebooklm.google.com") {
        return "notebooklm";
    }
    if url.contains("gemini.google.com") {
        return "gemini";
    }
    if url.ends_with(".pdf") || title.ends_with(".pdf") {
        return "pdf";
    }

    // Native apps.
    if bid.contains("anthropic") || app == "claude" {
        return "claude";
    }
    if bid.contains("openai") || app == "chatgpt" {
        return "chatgpt";
    }
    if app == "preview" || app == "skim" || app == "pdf expert" {
        return "pdf";
    }
    if app == "notes" || app == "obsidian" || app == "bear" || app == "craft" {
        return "personal";
    }

    // Browsers without a matched URL → generic website.
    let browsers = [
        "safari",
        "google chrome",
        "google chrome canary",
        "chromium",
        "brave browser",
        "arc",
        "firefox",
        "microsoft edge",
        "vivaldi",
        "opera",
    ];
    if browsers.iter().any(|b| app == *b) {
        return "website";
    }

    "other"
}

/// Friendly label for a source code.
pub fn label(code: &str) -> &'static str {
    match code {
        "claude" => "Claude",
        "chatgpt" => "ChatGPT",
        "notebooklm" => "NotebookLM",
        "gemini" => "Gemini",
        "pdf" => "PDF",
        "website" => "Website",
        "personal" => "Personal",
        _ => "Other",
    }
}
