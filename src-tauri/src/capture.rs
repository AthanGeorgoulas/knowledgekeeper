use crate::models::CaptureContext;
use anyhow::Result;
use std::process::Command;

/// Outcome of a capture attempt.
#[derive(Debug, Clone)]
pub enum CaptureOutcome {
    Selected {
        text: String,
        ctx: CaptureContext,
        from_existing_clipboard: bool,
    },
    NoSelection(CaptureContext),
}

/// Run an AppleScript snippet via `osascript` and return stdout (trimmed).
///
/// We force `LANG=en_US.UTF-8` so non-ASCII output (Greek, emoji, etc.)
/// is preserved instead of being transcoded to MacRoman/`?`.
fn osascript(script: &str) -> Result<String> {
    let out = Command::new("osascript")
        .env("LANG", "en_US.UTF-8")
        .env("LC_ALL", "en_US.UTF-8")
        .arg("-e")
        .arg(script)
        .output()?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).to_string();
        anyhow::bail!("osascript failed: {err}");
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Detect the frontmost application (name + bundle id).
pub fn frontmost_app() -> Result<(Option<String>, Option<String>)> {
    let script = r#"
        tell application "System Events"
            set frontApp to first application process whose frontmost is true
            set appName to name of frontApp
            try
                set bid to bundle identifier of frontApp
            on error
                set bid to ""
            end try
            return appName & "|" & bid
        end tell
    "#;
    let raw = osascript(script).unwrap_or_default();
    let mut parts = raw.splitn(2, '|');
    let name = parts.next().map(str::to_string).filter(|s| !s.is_empty());
    let bid = parts.next().map(str::to_string).filter(|s| !s.is_empty());
    Ok((name, bid))
}

/// Best-effort lookup of the active tab's URL + title for known browsers.
pub fn browser_tab(app_name: &str) -> Option<(String, String)> {
    let script = match app_name {
        "Safari" => Some(
            r#"
            tell application "Safari"
                if (count of windows) = 0 then return ""
                set theTab to current tab of front window
                set u to URL of theTab
                set t to name of theTab
                return u & "||" & t
            end tell
            "#,
        ),
        "Google Chrome" | "Google Chrome Canary" | "Chromium" | "Brave Browser" | "Arc" => {
            // Chromium-family + Arc share the same AppleScript dictionary.
            Some(
                r#"
                tell application (path to frontmost application as text)
                    if (count of windows) = 0 then return ""
                    set theTab to active tab of front window
                    set u to URL of theTab
                    set t to title of theTab
                    return u & "||" & t
                end tell
                "#,
            )
        }
        _ => None,
    }?;

    let raw = osascript(script).ok()?;
    if raw.is_empty() {
        return None;
    }
    let mut parts = raw.splitn(2, "||");
    let url = parts.next()?.trim().to_string();
    let title = parts.next().unwrap_or("").trim().to_string();
    if url.is_empty() {
        return None;
    }
    Some((url, title))
}

/// Read the current pasteboard contents (text only).
///
/// `pbpaste` honours `LANG`/`LC_CTYPE`. When the app is launched from
/// Finder/launchd those env vars are empty → pbpaste falls back to the
/// `C` locale and any Greek (or other non-ASCII) characters get mangled
/// into `?`. Forcing UTF-8 keeps the bytes intact.
pub fn read_pasteboard() -> Result<String> {
    let out = Command::new("pbpaste")
        .env("LANG", "en_US.UTF-8")
        .env("LC_ALL", "en_US.UTF-8")
        .output()?;
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

/// Build the capture context (app + browser tab info).
fn build_context() -> Result<CaptureContext> {
    let (app_name, bundle_id) = frontmost_app()?;
    let (url, title) = if let Some(name) = app_name.as_deref() {
        browser_tab(name).map(|(u, t)| (Some(u), Some(t))).unwrap_or((None, None))
    } else {
        (None, None)
    };
    Ok(CaptureContext {
        app_name,
        bundle_id,
        url,
        title,
    })
}

/// Capture: read whatever is currently on the clipboard.
///
/// The shortcut is `⌃⇧C`, meaning the user has already pressed `⌘C` in
/// the source app. We just read it. No keystroke synthesis, no
/// Accessibility permission required.
pub fn capture_selection() -> Result<CaptureOutcome> {
    let ctx = build_context()?;
    let selected = read_pasteboard().unwrap_or_default();

    if selected.trim().is_empty() {
        Ok(CaptureOutcome::NoSelection(ctx))
    } else {
        Ok(CaptureOutcome::Selected {
            text: selected,
            ctx,
            from_existing_clipboard: true,
        })
    }
}
