//! Documented local Work/Codex lifecycle hooks, reduced to enums/counters before
//! persistence or transport. Never retain prompts, answers, commands or file names.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

pub const EVENTS: &[&str] = &[
    "SessionStart",
    "SessionEnd",
    "UserPromptSubmit",
    "PreToolUse",
    "PermissionRequest",
    "PostToolUse",
    "PreModelRequest",
    "PostModelRequest",
    "PreCompact",
    "PostCompact",
    "SubagentStart",
    "SubagentStop",
    "Stop",
    "Interrupt",
];

pub fn opaque(value: &str) -> String {
    // Opaque identity only, not an authentication boundary. Never use as a secret.
    let hash = value.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    format!("{hash:016x}")
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tool {
    Read,
    Edit,
    Write,
    Search,
    Commands,
    Tests,
    Build,
    Plan,
    Agent,
    Question,
    Browser,
    Github,
    Documents,
    Media,
    #[default]
    Other,
}
impl Tool {
    pub fn short(self) -> &'static str {
        match self {
            Self::Read => "Read",
            Self::Edit => "Edit",
            Self::Write => "Write",
            Self::Search => "Search",
            Self::Commands => "Cmd",
            Self::Tests => "Test",
            Self::Build => "Build",
            Self::Plan => "Plan",
            Self::Agent => "Agent",
            Self::Question => "Ask",
            Self::Browser => "Browse",
            Self::Github => "GitHub",
            Self::Documents => "Docs",
            Self::Media => "Media",
            Self::Other => "Tool",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Read => "Reading files",
            Self::Edit => "Editing files",
            Self::Write => "Writing files",
            Self::Search => "Searching",
            Self::Commands => "Running commands",
            Self::Tests => "Running tests",
            Self::Build => "Building",
            Self::Plan => "Updating the plan",
            Self::Agent => "Delegating work",
            Self::Question => "Waiting for your answer",
            Self::Browser => "Using the browser",
            Self::Github => "Working with GitHub",
            Self::Documents => "Working with documents",
            Self::Media => "Working with media",
            Self::Other => "Using a tool",
        }
    }
}

pub fn tool_kind(name: &str, input: &Value) -> Tool {
    match name {
        "Read" | "read_file" => Tool::Read,
        "Edit" | "apply_patch" => Tool::Edit,
        "Write" | "write_file" => Tool::Write,
        "Grep" | "Glob" | "WebSearch" | "search_query" => Tool::Search,
        "update_plan" | "TodoWrite" => Tool::Plan,
        "Agent" | "spawn_agent" | "Task" => Tool::Agent,
        "AskUserQuestion" | "request_user_input" | "request_user_input_async" => Tool::Question,
        "Bash" | "PowerShell" | "exec_command" => {
            let command = input["command"].as_str().or(input["cmd"].as_str()).unwrap_or("").trim_start();
            // Prefix classification only; the command is never stored/displayed.
            if [
                "cargo test",
                "cargo t ",
                "npm test",
                "npm run test",
                "pytest",
                "python -m pytest",
                "dotnet test",
                "ctest",
                "node --test",
            ]
            .iter()
            .any(|p| command.starts_with(p))
            {
                Tool::Tests
            } else if ["cargo build", "npm run build", "dotnet build", "cmake --build"]
                .iter()
                .any(|p| command.starts_with(p))
            {
                Tool::Build
            } else if ["rg ", "grep ", "Select-String "].iter().any(|p| command.starts_with(p)) {
                Tool::Search
            } else if ["Get-Content ", "cat ", "type "].iter().any(|p| command.starts_with(p)) {
                Tool::Read
            } else {
                Tool::Commands
            }
        }
        name if name.starts_with("mcp__") => {
            if name.contains("github") {
                Tool::Github
            } else if name.contains("browser") || name.contains("cua") || name.contains("playwright") {
                Tool::Browser
            } else if ["document", "sheets", "slides", "drive", "artifact"].iter().any(|part| name.contains(part)) {
                Tool::Documents
            } else if ["image", "video", "descript", "canva"].iter().any(|part| name.contains(part)) {
                Tool::Media
            } else if name.ends_with("update_plan") {
                Tool::Plan
            } else {
                Tool::Other
            }
        }
        _ => Tool::Other,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    #[default]
    Ready,
    Thinking,
    Tool,
    Approval,
    Question,
    Compacting,
    Compacted,
    ModelFailed,
    ModelCancelled,
    Ended,
    Interrupted,
    Closed,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct HookState {
    pub version: u32,
    pub id: String,
    pub revision: u64,
    pub updated_ms: u64,
    pub turn: String,
    pub phase: Phase,
    pub last_tool: Tool,
    pub recent: Vec<Tool>,
    pub calls: u32,
    pub failures: u32,
    pub model_failures: u32,
    pub compactions: u32,
    pub tokens: u64,
    pub plan_done: u32,
    pub plan_total: u32,
    pub file_targets: BTreeSet<String>,
    pub agents: BTreeSet<String>,
    pub pending: BTreeMap<String, Tool>,
    pub finished: BTreeSet<String>,
    pub waiting_tool: Option<Tool>,
    #[serde(default)]
    pub last_call: String,
    #[serde(default)]
    pub call_names: BTreeMap<String, String>,
    #[serde(default)]
    pub waiting_call: Option<String>,
    pub terminal: bool,
}

impl HookState {
    pub fn apply(&mut self, event: &Value, now: u64) -> bool {
        let Some(name) = event["hook_event_name"].as_str().filter(|name| EVENTS.contains(name)) else {
            return false;
        };
        let Some(session) = event["session_id"].as_str().filter(|s| !s.is_empty() && s.len() <= 512) else {
            return false;
        };
        let id = opaque(session);
        if !self.id.is_empty() && self.id != id {
            return false;
        }
        let turn = event["turn_id"].as_str().map(opaque).unwrap_or_default();
        if !self.turn.is_empty() && !turn.is_empty() && self.turn != turn && name != "UserPromptSubmit" {
            return false;
        }
        let revision = self.revision;
        if name == "UserPromptSubmit" {
            *self = Self {
                id: id.clone(),
                turn: turn.clone(),
                ..Default::default()
            };
        }
        self.id = id;
        self.version = 1;
        if self.turn.is_empty() {
            self.turn = turn;
        }
        let tool = tool_kind(event["tool_name"].as_str().unwrap_or(""), &event["tool_input"]);
        let call = event["tool_use_id"].as_str().map(opaque).unwrap_or_else(|| format!("missing-{}", revision + 1));
        match name {
            "SessionStart" => {
                if revision == 0 {
                    self.phase = Phase::Ready;
                }
            }
            "UserPromptSubmit" => {
                self.phase = Phase::Thinking;
            }
            "PreToolUse" if !self.terminal => {
                if !self.pending.contains_key(&call) && self.pending.len() < 128 {
                    self.pending.insert(call.clone(), tool);
                    self.calls = self.calls.saturating_add(1);
                    self.recent.insert(0, tool);
                    self.recent.truncate(3);
                }
                self.last_tool = tool;
                self.last_call = call.clone();
                if self.call_names.len() < 128 {
                    self.call_names.insert(call, opaque(event["tool_name"].as_str().unwrap_or("")));
                }
                self.inspect_counts(tool, &event["tool_input"]);
                if self.waiting_tool.is_none() {
                    self.phase = if tool == Tool::Question { Phase::Question } else { Phase::Tool };
                }
            }
            "PermissionRequest" if !self.terminal => {
                self.waiting_tool = Some(tool);
                self.last_tool = tool;
                self.phase = Phase::Approval;
                self.waiting_call = event["tool_use_id"].as_str().map(opaque).or_else(|| {
                    (self.call_names.get(&self.last_call) == Some(&opaque(event["tool_name"].as_str().unwrap_or("")))).then(|| self.last_call.clone())
                });
            }
            "PostToolUse" if !self.terminal => {
                if self.finished.contains(&call) {
                    return false;
                }
                if self.finished.len() < 256 {
                    self.finished.insert(call.clone());
                }
                self.pending.remove(&call);
                let response = &event["tool_response"];
                if response["isError"] == true || response["is_error"] == true || response["exit_code"].as_i64().is_some_and(|code| code != 0) {
                    self.failures = self.failures.saturating_add(1);
                }
                if self.waiting_call.as_ref() == Some(&call) {
                    self.waiting_tool = None;
                    self.waiting_call = None;
                }
                if self.waiting_tool.is_none() {
                    self.phase = Phase::Thinking;
                }
            }
            "PreModelRequest" if event["agent_id"].as_str().is_none_or(|s| s.is_empty()) => {
                self.terminal = false;
                if self.waiting_tool.is_none() {
                    self.phase = Phase::Thinking;
                }
            }
            "PostModelRequest" if !self.terminal => {
                if let Some(tokens) = event["token_usage"]["total_tokens"].as_u64() {
                    self.tokens = self.tokens.saturating_add(tokens.min(1_000_000_000));
                }
                match event["status"].as_str() {
                    Some("failed") => {
                        self.model_failures = self.model_failures.saturating_add(1);
                        self.phase = Phase::ModelFailed;
                    }
                    Some("cancelled") => self.phase = Phase::ModelCancelled,
                    _ => {}
                }
            }
            "PreCompact" if !self.terminal => {
                self.phase = Phase::Compacting;
            }
            "PostCompact" if !self.terminal => {
                self.compactions = self.compactions.saturating_add(1);
                self.phase = Phase::Compacted;
            }
            "SubagentStart" => {
                if self.agents.len() < 128 {
                    if let Some(id) = event["agent_id"].as_str() {
                        self.agents.insert(opaque(id));
                    }
                }
            }
            "SubagentStop" => {
                if let Some(id) = event["agent_id"].as_str() {
                    self.agents.remove(&opaque(id));
                }
            }
            "Stop" => {
                self.phase = Phase::Ended;
                self.terminal = true;
                self.waiting_tool = None;
                self.pending.clear();
            }
            "Interrupt" => {
                self.phase = Phase::Interrupted;
                self.terminal = true;
                self.waiting_tool = None;
                self.pending.clear();
            }
            "SessionEnd" => {
                self.phase = Phase::Closed;
                self.terminal = true;
                self.waiting_tool = None;
                self.pending.clear();
            }
            _ => return false,
        }
        self.updated_ms = now;
        self.revision = revision.saturating_add(1);
        true
    }

    fn inspect_counts(&mut self, tool: Tool, input: &Value) {
        if tool == Tool::Plan {
            if let Some(plan) = input["plan"].as_array().or_else(|| input["todos"].as_array()).filter(|p| p.len() <= 1000) {
                self.plan_total = plan.len() as u32;
                self.plan_done = plan.iter().filter(|item| item["status"] == "completed").count() as u32;
            }
        }
        if matches!(tool, Tool::Edit | Tool::Write) {
            if let Some(path) = input["file_path"].as_str() {
                if self.file_targets.len() < 256 {
                    self.file_targets.insert(opaque(path));
                }
            }
            if let Some(patch) = input["command"].as_str() {
                for line in patch.lines() {
                    for prefix in ["*** Add File: ", "*** Update File: ", "*** Delete File: ", "*** Move to: "] {
                        if let Some(path) = line.strip_prefix(prefix) {
                            if self.file_targets.len() < 256 {
                                self.file_targets.insert(opaque(path.trim()));
                            }
                        }
                    }
                }
            }
        }
    }

    pub fn activity(&self) -> Value {
        let (state, title) = match self.phase {
            Phase::Ready | Phase::Closed => ("clear", "Local Work session"),
            Phase::Thinking => ("run", "Work is thinking"),
            Phase::Tool => ("run", self.last_tool.label()),
            Phase::Approval => ("wait", "Work needs approval"),
            Phase::Question => ("wait", "Work is asking a question"),
            Phase::Compacting => ("run", "Work is compacting context"),
            Phase::Compacted => ("run", "Work compacted context"),
            Phase::ModelFailed => ("run", "Model request failed; may retry"),
            Phase::ModelCancelled => ("run", "Model request cancelled"),
            Phase::Ended => ("done", "Work turn ended"),
            Phase::Interrupted => ("done", "Work was interrupted"),
        };
        let mut details = vec![format!("{} calls", self.calls)];
        if self.plan_total > 0 {
            details.push(format!("plan {}/{}", self.plan_done, self.plan_total));
        }
        if !self.file_targets.is_empty() {
            details.push(format!("{} file targets", self.file_targets.len()));
        }
        if !self.agents.is_empty() {
            details.push(format!("{} subagents", self.agents.len()));
        }
        if self.failures > 0 {
            details.push(format!("{} tool errors", self.failures));
        }
        if self.model_failures > 0 {
            details.push(format!("{} model errors", self.model_failures));
        }
        if self.compactions > 0 {
            details.push(format!("{} compactions", self.compactions));
        }
        if self.tokens > 0 {
            details.push(format!("{} tokens", self.tokens));
        }
        if self.recent.len() > 1 {
            details.push(format!("recent {}", self.recent.iter().map(|t| t.short()).collect::<Vec<_>>().join(">")));
        }
        let text: String = details.join(" | ").chars().take(120).collect();
        let mut body = json!({"app":"ChatGPT Desktop Bridge","title":title,"text":text,"state":state,"icon":"glyph:E8F2","accent":"#10A37F"});
        if self.plan_total > 0 && state == "run" && self.plan_done < self.plan_total {
            body["progress"] = json!(self.plan_done * 100 / self.plan_total);
        }
        body
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn event(name: &str) -> Value {
        json!({"hook_event_name":name,"session_id":"secret-session","turn_id":"turn-one"})
    }
    #[test]
    fn detailed_tool_plan_and_privacy() {
        let mut s = HookState::default();
        let mut start = event("UserPromptSubmit");
        start["prompt"] = json!("PRIVATE_PROMPT");
        s.apply(&start, 1);
        let mut plan = event("PreToolUse");
        plan["tool_name"] = json!("update_plan");
        plan["tool_input"] = json!({"plan":[{"step":"SECRET_TASK","status":"completed"},{"step":"secret2","status":"in_progress"}]});
        s.apply(&plan, 2);
        assert_eq!(s.activity()["progress"], 50);
        let mut edit = event("PreToolUse");
        edit["tool_name"] = json!("apply_patch");
        edit["tool_input"] = json!({"command":"*** Update File: C:/PRIVATE_NAME.txt\n+PASSWORD=secret"});
        s.apply(&edit, 3);
        assert_eq!(s.file_targets.len(), 1);
        assert_eq!(s.activity()["title"], "Editing files");
        let persisted = serde_json::to_string(&s).unwrap();
        let sent = s.activity().to_string();
        for secret in ["PRIVATE_PROMPT", "SECRET_TASK", "PRIVATE_NAME", "PASSWORD", "secret-session"] {
            assert!(!persisted.contains(secret));
            assert!(!sent.contains(secret));
        }
    }
    #[test]
    fn specific_categories_do_not_display_commands() {
        assert_eq!(tool_kind("Bash", &json!({"command":"cargo test --secret=X"})), Tool::Tests);
        assert_eq!(tool_kind("Bash", &json!({"command":"npm run build"})), Tool::Build);
        assert_eq!(tool_kind("mcp__github_create_pull_request", &json!({})), Tool::Github);
        assert_eq!(tool_kind("mcp__cua_repl_js", &json!({})), Tool::Browser);
        assert_eq!(tool_kind("unknown-secret-tool", &json!({})), Tool::Other);
    }
    #[test]
    fn permission_stays_waiting_until_its_tool_returns() {
        let mut s = HookState::default();
        let mut e = event("PreToolUse");
        e["tool_name"] = json!("Bash");
        e["tool_use_id"] = json!("call-one");
        s.apply(&e, 0);
        e["hook_event_name"] = json!("PermissionRequest");
        e.as_object_mut().unwrap().remove("tool_use_id");
        s.apply(&e, 1);
        assert_eq!(s.activity()["state"], "wait");
        e["hook_event_name"] = json!("PostToolUse");
        e["tool_name"] = json!("Read");
        s.apply(&e, 2);
        assert_eq!(s.phase, Phase::Approval);
        e["tool_name"] = json!("Bash");
        e["tool_use_id"] = json!("other-call");
        s.apply(&e, 3);
        assert_eq!(s.phase, Phase::Approval);
        e["tool_use_id"] = json!("call-one");
        s.apply(&e, 4);
        assert_eq!(s.phase, Phase::Thinking);
    }
    #[test]
    fn late_tool_cannot_revive_a_stopped_turn_and_old_turn_is_rejected() {
        let mut s = HookState::default();
        s.apply(&event("UserPromptSubmit"), 1);
        s.apply(&event("Stop"), 2);
        assert!(!s.apply(&event("PostToolUse"), 3));
        assert_eq!(s.activity()["state"], "done");
        let mut next = event("UserPromptSubmit");
        next["turn_id"] = json!("new-turn");
        s.apply(&next, 4);
        assert!(!s.apply(&event("Stop"), 5));
        assert_eq!(s.phase, Phase::Thinking);
        let mut end = event("SessionEnd");
        end.as_object_mut().unwrap().remove("turn_id");
        assert!(s.apply(&end, 6));
        assert_eq!(s.phase, Phase::Closed);
    }
    #[test]
    fn subagents_and_compaction_do_not_end_main_work() {
        let mut s = HookState::default();
        let mut e = event("SubagentStart");
        e["agent_id"] = json!("secret-agent");
        s.apply(&e, 1);
        assert_eq!(s.agents.len(), 1);
        e["hook_event_name"] = json!("SubagentStop");
        s.apply(&e, 2);
        assert!(s.agents.is_empty());
        s.apply(&event("PreCompact"), 3);
        assert_eq!(s.activity()["state"], "run");
        s.apply(&event("PostCompact"), 4);
        assert_eq!(s.compactions, 1);
    }
    #[test]
    fn model_failures_not_task_failures_and_interrupt_not_success() {
        let mut s = HookState::default();
        let mut e = event("PostModelRequest");
        e["status"] = json!("failed");
        e["error"] = json!("PRIVATE_ERROR");
        s.apply(&e, 1);
        assert_eq!(s.activity()["state"], "run");
        assert_eq!(s.model_failures, 1);
        s.apply(&event("PreModelRequest"), 2);
        assert_eq!(s.phase, Phase::Thinking);
        s.apply(&event("Interrupt"), 3);
        assert_eq!(s.activity()["title"], "Work was interrupted");
        assert!(!serde_json::to_string(&s).unwrap().contains("PRIVATE_ERROR"));
    }
}
