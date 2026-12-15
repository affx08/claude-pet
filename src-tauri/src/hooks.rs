//! Adds/removes Claude Code hooks in ~/.claude/settings.json that forward events to the pet.
//! Hooks call curl (ships with macOS, Linux, Windows 10+ and Git Bash), so nothing else is needed.
use serde_json::{json, Value};
use std::{fs, path::{Path, PathBuf}};

pub const PORT: u16 = 47823;
pub const TAG: &str = "/claude-pet/";
/// (event, seconds curl may wait). Prompts wait for you; everything else must never slow Claude down.
const EVENTS: [(&str, u32); 9] = [
    ("SessionStart", 3), ("UserPromptSubmit", 3), ("PreToolUse", 600), ("PostToolUse", 3),
    ("PermissionRequest", 600), ("Notification", 3), ("Stop", 3), ("SubagentStop", 3), ("SessionEnd", 3),
];
const MATCHED: [&str; 3] = ["PreToolUse", "PostToolUse", "PermissionRequest"];

pub fn settings_file() -> PathBuf {
    if let Some(d) = std::env::var_os("CLAUDE_CONFIG_DIR") {
        return PathBuf::from(d).join("settings.json");
    }
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).unwrap_or_default();
    PathBuf::from(home).join(".claude").join("settings.json")
}

fn command(ev: &str, t: u32) -> String {
    format!("curl -s --max-time {t} -X POST -H \"Content-Type: application/json\" --data-binary @- http://127.0.0.1:{PORT}{TAG}{ev} || true")
}

fn ours(entry: &Value) -> bool {
    entry["hooks"].as_array().is_some_and(|hs| hs.iter().any(|h| h["command"].as_str().is_some_and(|c| c.contains(TAG))))
}

fn read(file: &Path) -> Result<Value, String> {
    match fs::read_to_string(file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(json!({})),
        Err(e) => Err(format!("Could not read {}: {e}", file.display())),
        // never overwrite a settings file we can't parse: that would destroy the user's config
        Ok(s) if s.trim().is_empty() => Ok(json!({})),
        Ok(s) => match serde_json::from_str::<Value>(&s) {
            Ok(v) if v.is_object() => Ok(v),
            _ => Err(format!("{} is not valid JSON; fix it by hand, nothing was changed.", file.display())),
        },
    }
}

fn write(file: &Path, v: &Value) -> Result<(), String> {
    let e = |e: std::io::Error| e.to_string();
    if let Some(d) = file.parent() {
        fs::create_dir_all(d).map_err(e)?;
    }
    if file.exists() {
        fs::copy(file, file.with_extension("json.claude-pet.bak")).map_err(e)?;
    }
    fs::write(file, serde_json::to_string_pretty(v).unwrap() + "\n").map_err(e)
}

fn strip(mut s: Value) -> Value {
    if let Some(h) = s.get_mut("hooks").and_then(Value::as_object_mut) {
        for list in h.values_mut() {
            if let Some(a) = list.as_array_mut() {
                a.retain(|e| !ours(e));
            }
        }
        h.retain(|_, l| l.as_array().map_or(true, |a| !a.is_empty()));
        if h.is_empty() {
            s.as_object_mut().unwrap().remove("hooks");
        }
    }
    s
}

pub fn install(file: &Path) -> Result<(), String> {
    let mut s = strip(read(file)?);
    if !s["hooks"].is_object() {
        s["hooks"] = json!({});
    }
    for (ev, t) in EVENTS {
        let mut entry = json!({ "hooks": [{ "type": "command", "command": command(ev, t), "timeout": t + 5 }] });
        if MATCHED.contains(&ev) {
            entry["matcher"] = json!("*");
        }
        if !s["hooks"][ev].is_array() {
            s["hooks"][ev] = json!([]);
        }
        s["hooks"][ev].as_array_mut().unwrap().push(entry);
    }
    write(file, &s)
}

pub fn uninstall(file: &Path) -> Result<(), String> {
    if !file.exists() {
        return Ok(());
    }
    write(file, &strip(read(file)?))
}

pub fn installed(file: &Path) -> bool {
    read(file).ok().and_then(|s| s["hooks"].as_object().map(|h| h.values().any(|l| l.as_array().is_some_and(|a| a.iter().any(ours))))).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_keeps_user_hooks_and_uninstall_restores() {
        let dir = std::env::temp_dir().join(format!("claude-pet-test-{}", std::process::id()));
        let f = dir.join("settings.json");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let user = json!({"model":"opus","hooks":{"Stop":[{"hooks":[{"type":"command","command":"say done"}]}]}});
        fs::write(&f, user.to_string()).unwrap();

        install(&f).unwrap();
        install(&f).unwrap(); // idempotent
        let s: Value = serde_json::from_str(&fs::read_to_string(&f).unwrap()).unwrap();
        assert_eq!(s["hooks"]["Stop"].as_array().unwrap().len(), 2);
        assert_eq!(s["hooks"]["PreToolUse"][0]["matcher"], "*");
        assert!(installed(&f));

        uninstall(&f).unwrap();
        let s: Value = serde_json::from_str(&fs::read_to_string(&f).unwrap()).unwrap();
        assert_eq!(s, user);
        assert!(!installed(&f));

        fs::write(&f, "{ broken").unwrap();
        assert!(install(&f).is_err());
        assert_eq!(fs::read_to_string(&f).unwrap(), "{ broken");
        let _ = fs::remove_dir_all(&dir);
    }
}
