//! Fixed, content-free desktop status and conservative transitions.
use serde::Serialize;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Snapshot {
    pub readable: bool,
    pub windows: u32,
    pub working: u32,
    pub thinking: u32,
    pub attention: u32,
    pub completed: u32,
    pub failed: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Working,
    Thinking,
    Attention,
    Completed,
    Failed,
    Ended,
    Clear,
}

impl Status {
    pub fn api(self) -> (&'static str, &'static str) {
        match self {
            Self::Working => ("run", "ChatGPT desktop is working"),
            Self::Thinking => ("run", "ChatGPT desktop is thinking"),
            Self::Attention => ("wait", "ChatGPT needs your attention"),
            Self::Completed => ("done", "ChatGPT reports completion"),
            Self::Failed => ("wait", "ChatGPT reports an error"),
            Self::Ended => ("done", "ChatGPT desktop activity ended"),
            Self::Clear => ("clear", "ChatGPT desktop"),
        }
    }
}

#[derive(Default)]
pub struct Detector {
    last: Option<Status>,
    quiet_since: Option<u64>,
    completion_count: u32,
    failure_count: u32,
    seen_active: bool,
}

impl Detector {
    pub fn sample(&mut self, s: Snapshot, now: u64) -> Option<Status> {
        let next = if !s.readable {
            // Closed/minimized/inaccessible is UNKNOWN, never successful completion.
            self.seen_active = false;
            self.quiet_since = None;
            self.completion_count = s.completed;
            self.failure_count = s.failed;
            self.last.map(|_| Status::Clear)
        } else if s.attention > 0 {
            self.seen_active = true;
            self.quiet_since = None;
            Some(Status::Attention)
        } else if s.thinking > 0 || s.working > 0 {
            self.seen_active = true;
            self.quiet_since = None;
            Some(if s.thinking > 0 { Status::Thinking } else { Status::Working })
        } else if self.seen_active && s.failed > self.failure_count {
            self.seen_active = false;
            Some(Status::Failed)
        } else if self.seen_active && s.completed > self.completion_count {
            self.seen_active = false;
            Some(Status::Completed)
        } else if self.seen_active {
            let since = *self.quiet_since.get_or_insert(now);
            if now.saturating_sub(since) >= 3000 {
                self.seen_active = false;
                Some(Status::Ended)
            } else {
                self.last
            }
        } else {
            self.last
        };
        self.completion_count = s.completed;
        self.failure_count = s.failed;
        if next != self.last {
            self.last = next;
            next
        } else {
            None
        }
    }
}

pub fn trusted_family(family: &str) -> bool {
    matches!(family, "OpenAI.Codex_2p2nqsd0c76g0" | "OpenAI.ChatGPT-Desktop_2p2nqsd0c76g0")
}

/// Only exact accessibility status labels; no transcript substring searches.
pub fn add_label(s: &mut Snapshot, label: &str) {
    match label {
        "Working" | "Running" => s.working += 1,
        "Thinking" | "Reasoning" => s.thinking += 1,
        "Waiting for approval"
        | "Approval required"
        | "Needs approval"
        | "Needs your approval"
        | "Awaiting approval"
        | "Waiting for your approval"
        | "Awaiting your approval"
        | "Needs attention"
        | "Needs input"
        | "Needs your input"
        | "Waiting for input" => s.attention += 1,
        "Completed" | "Task completed" => s.completed += 1,
        "Failed" | "Task failed" => s.failed += 1,
        _ => {}
    }
}

pub const LABELS: &[&str] = &[
    "Working",
    "Running",
    "Thinking",
    "Reasoning",
    "Waiting for approval",
    "Approval required",
    "Needs approval",
    "Needs your approval",
    "Awaiting approval",
    "Waiting for your approval",
    "Awaiting your approval",
    "Needs attention",
    "Needs input",
    "Needs your input",
    "Waiting for input",
    "Completed",
    "Task completed",
    "Failed",
    "Task failed",
];

#[cfg(test)]
mod tests {
    use super::*;
    fn snap() -> Snapshot {
        Snapshot {
            readable: true,
            windows: 1,
            ..Default::default()
        }
    }
    #[test]
    fn lifecycle_and_quiet_debounce() {
        let mut d = Detector::default();
        assert_eq!(d.sample(snap(), 0), None);
        assert_eq!(d.sample(Snapshot { working: 1, ..snap() }, 1), Some(Status::Working));
        assert_eq!(d.sample(Snapshot { thinking: 1, ..snap() }, 2), Some(Status::Thinking));
        assert_eq!(d.sample(Snapshot { attention: 1, ..snap() }, 3), Some(Status::Attention));
        assert_eq!(d.sample(snap(), 4), None);
        assert_eq!(d.sample(snap(), 3003), None);
        assert_eq!(d.sample(snap(), 3004), Some(Status::Ended));
        assert_eq!(d.sample(snap(), 9000), None);
    }
    #[test]
    fn unavailable_never_means_success() {
        let mut d = Detector::default();
        d.sample(Snapshot { working: 1, ..snap() }, 0);
        assert_eq!(d.sample(Snapshot::default(), 100), Some(Status::Clear));
        assert_eq!(d.sample(snap(), 9000), None);
    }
    #[test]
    fn existing_completion_is_not_a_new_task_completion() {
        let mut d = Detector::default();
        let old = Snapshot { completed: 1, ..snap() };
        assert_eq!(d.sample(old, 0), None);
        d.sample(Snapshot { working: 1, ..old }, 1);
        assert_eq!(d.sample(old, 2), None);
        assert_eq!(d.sample(Snapshot { completed: 2, ..snap() }, 3), Some(Status::Completed));
    }
    #[test]
    fn labels_and_identity_are_exact() {
        let mut s = snap();
        for label in ["My task is Working", "Working on secret.txt", "Completed yesterday", "Error", "Stop"] {
            add_label(&mut s, label);
        }
        assert_eq!(s, snap());
        add_label(&mut s, "Working");
        add_label(&mut s, "Needs attention");
        assert_eq!((s.working, s.attention), (1, 1));
        assert!(trusted_family("OpenAI.Codex_2p2nqsd0c76g0"));
        assert!(!trusted_family("OpenAI.Codex_attacker"));
    }
    #[test]
    fn remaining_background_work_and_attention_take_precedence() {
        let mut d = Detector::default();
        assert_eq!(d.sample(Snapshot { working: 2, ..snap() }, 0), Some(Status::Working));
        assert_eq!(
            d.sample(
                Snapshot {
                    working: 1,
                    completed: 1,
                    ..snap()
                },
                5000
            ),
            None
        );
        assert_eq!(
            d.sample(
                Snapshot {
                    working: 1,
                    attention: 1,
                    ..snap()
                },
                6000
            ),
            Some(Status::Attention)
        );
        assert_eq!(d.sample(Snapshot { working: 1, ..snap() }, 7000), Some(Status::Working));
        assert_eq!(d.sample(Snapshot { failed: 1, ..snap() }, 8000), Some(Status::Failed));
    }
}
