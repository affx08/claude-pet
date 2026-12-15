//! Pure logic: Claude Code hook events -> pet mood, and card answers -> hook replies.
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;

/// Esc-interrupts send no Stop, so sessions that go quiet this long fade back to idle.
pub const STALE_MS: u64 = 5 * 60 * 1000;

struct Sess {
    state: &'static str,
    label: String,
    project: String,
    t: u64,
}

#[derive(Default)]
pub struct Sessions {
    m: HashMap<String, Sess>,
}

#[derive(Serialize, Debug)]
pub struct Mood {
    pub state: &'static str,
    pub label: String,
    pub project: String,
    pub working: usize,
    pub sessions: usize,
}

fn rank(s: &str) -> u8 {
    match s {
        "waiting" => 2,
        "working" => 1,
        _ => 0,
    }
}

pub fn tool_label(name: &str, input: &Value) -> String {
    let base = match name {
        "Bash" => "Running a command".to_string(),
        "Edit" | "MultiEdit" => "Editing".into(),
        "Write" => "Writing".into(),
        "Read" => "Reading".into(),
        "Grep" => "Searching".into(),
        "Glob" => "Finding files".into(),
        "WebFetch" => "Browsing".into(),
        "WebSearch" => "Searching the web".into(),
        "Task" | "Agent" => "Asking a helper".into(),
        "TodoWrite" => "Making a plan".into(),
        "NotebookEdit" => "Editing notebook".into(),
        "AskUserQuestion" => "Has a question".into(),
        "ExitPlanMode" => "Plan ready".into(),
        n if n.starts_with("mcp__") => format!("Using {}", n.split("__").nth(1).unwrap_or(n)),
        n => format!("Using {n}"),
    };
    let file = input.get("file_path").or_else(|| input.get("notebook_path")).and_then(Value::as_str);
    match file.and_then(|f| Path::new(f).file_name()).and_then(|f| f.to_str()) {
        Some(f) => format!("{base} {f}"),
        None => base,
    }
}

pub fn kind_of(ev: &Value) -> &'static str {
    match ev["tool_name"].as_str() {
        Some("AskUserQuestion") => "question",
        Some("ExitPlanMode") => "plan",
        _ => "permission",
    }
}

impl Sessions {
    /// Returns Some("done") when a session just finished working (the pet celebrates).
    pub fn event(&mut self, name: &str, ev: &Value, now: u64) -> Option<&'static str> {
        let id = ev["session_id"].as_str().unwrap_or("default").to_string();
        if name == "SessionEnd" {
            self.m.remove(&id);
            return None;
        }
        let s = self.m.entry(id).or_insert(Sess { state: "idle", label: String::new(), project: String::new(), t: now });
        s.t = now;
        if let Some(p) = ev["cwd"].as_str().and_then(|c| Path::new(c).file_name()).and_then(|f| f.to_str()) {
            s.project = p.to_string();
        }
        let mut fx = None;
        match name {
            "UserPromptSubmit" => (s.state, s.label) = ("working", "Thinking…".into()),
            "PreToolUse" => {
                s.state = "working";
                s.label = tool_label(ev["tool_name"].as_str().unwrap_or(""), &ev["tool_input"]);
            }
            "PostToolUse" | "SubagentStop" => s.state = "working",
            "Notification" => (s.state, s.label) = ("waiting", ev["message"].as_str().unwrap_or("Your turn!").into()),
            "Stop" => {
                if s.state == "working" {
                    fx = Some("done");
                }
                (s.state, s.label) = ("idle", String::new());
            }
            _ => {}
        }
        fx
    }

    pub fn summary(&self, now: u64) -> Mood {
        let mut m = Mood { state: "idle", label: String::new(), project: String::new(), working: 0, sessions: self.m.len() };
        let mut latest = 0;
        for s in self.m.values().filter(|s| now.saturating_sub(s.t) <= STALE_MS) {
            if s.state == "working" {
                m.working += 1;
            }
            if rank(s.state) > rank(m.state) || (s.state == m.state && s.t > latest) {
                m.state = s.state;
                m.label = s.label.clone();
                m.project = s.project.clone();
                latest = s.t;
            }
        }
        m
    }
}

/// r = { action: answers|allow|allowAlways|acceptEdits|deny|terminal, answers, message }
pub fn build_reply(event: &str, ev: &Value, r: &Value) -> Option<Value> {
    let action = r["action"].as_str().unwrap_or("terminal");
    if action == "terminal" {
        return None;
    }
    let mut input = ev["tool_input"].clone();
    if !input.is_object() {
        input = json!({});
    }
    let answers = if r["answers"].is_object() { r["answers"].clone() } else { json!({}) };
    if event == "PreToolUse" {
        input["answers"] = answers;
        return Some(json!({ "hookSpecificOutput": {
            "hookEventName": "PreToolUse", "permissionDecision": "allow",
            "permissionDecisionReason": "Answered in Claude Pet", "updatedInput": input } }));
    }
    let decision = match action {
        "answers" => {
            input["answers"] = answers;
            json!({ "behavior": "allow", "updatedInput": input })
        }
        "allow" => json!({ "behavior": "allow" }),
        "allowAlways" => json!({ "behavior": "allow",
            "updatedPermissions": if ev["permission_suggestions"].is_array() { ev["permission_suggestions"].clone() } else { json!([]) } }),
        "acceptEdits" => json!({ "behavior": "allow",
            "updatedPermissions": [{ "type": "setMode", "mode": "acceptEdits", "destination": "session" }] }),
        _ => json!({ "behavior": "deny",
            "message": r["message"].as_str().filter(|m| !m.trim().is_empty()).unwrap_or("The user said no in Claude Pet.") }),
    };
    Some(json!({ "hookSpecificOutput": { "hookEventName": "PermissionRequest", "decision": decision } }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moods_follow_hooks() {
        let mut s = Sessions::default();
        let a = json!({"session_id":"a","cwd":"/x/proj"});
        s.event("UserPromptSubmit", &a, 0);
        assert_eq!(s.summary(1).state, "working");
        s.event("PreToolUse", &json!({"session_id":"a","tool_name":"Edit","tool_input":{"file_path":"/x/proj/main.rs"}}), 2);
        let m = s.summary(3);
        assert_eq!((m.label.as_str(), m.project.as_str(), m.working), ("Editing main.rs", "proj", 1));
        s.event("Notification", &json!({"session_id":"b","message":"Claude needs you"}), 4);
        assert_eq!(s.summary(5).state, "waiting");
        assert_eq!(s.event("Stop", &a, 6), Some("done"));
        assert_eq!(s.event("Stop", &a, 7), None);
        assert_eq!(s.summary(STALE_MS + 10).state, "idle"); // b went stale
        s.event("SessionEnd", &a, 8);
        assert_eq!(s.summary(9).sessions, 1);
    }

    #[test]
    fn replies_match_claude_code_shapes() {
        let ev = json!({"tool_name":"AskUserQuestion","tool_input":{"questions":[]},"permission_suggestions":[{"type":"addRules"}]});
        let r = build_reply("PreToolUse", &ev, &json!({"action":"answers","answers":{"Q?":"A"}})).unwrap();
        assert_eq!(r["hookSpecificOutput"]["permissionDecision"], "allow");
        assert_eq!(r["hookSpecificOutput"]["updatedInput"]["answers"]["Q?"], "A");
        assert_eq!(r["hookSpecificOutput"]["updatedInput"]["questions"], json!([]));
        let r = build_reply("PermissionRequest", &ev, &json!({"action":"allowAlways"})).unwrap();
        assert_eq!(r["hookSpecificOutput"]["decision"]["updatedPermissions"][0]["type"], "addRules");
        let r = build_reply("PermissionRequest", &ev, &json!({"action":"deny","message":" "})).unwrap();
        assert_eq!(r["hookSpecificOutput"]["decision"]["behavior"], "deny");
        assert!(r["hookSpecificOutput"]["decision"]["message"].as_str().unwrap().contains("no"));
        assert!(build_reply("PermissionRequest", &ev, &json!({"action":"terminal"})).is_none());
        assert_eq!(kind_of(&ev), "question");
        assert_eq!(tool_label("mcp__github__create_issue", &json!({})), "Using github");
    }
}
