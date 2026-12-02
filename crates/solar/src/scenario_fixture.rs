//! Development data for screen comparisons and performance budgets
//! (`tests/visual`, `tests/perf`): Monos seeded into the isolated development
//! database, so a run starts in a known state without clicking.
//!
//! - `--monos-fixture N` adds N Monos working on the launch project, each with
//!   its own Claude chat. Their names, mascots and colours follow the roster's
//!   order, so every run looks the same.
//! - `--open-mono` also opens the first one when the window appears.
//! - `--mono-asks TEXT` queues TEXT as the first Mono's message. With
//!   `SOLAR_CLAUDE_BINARY` pointing at `tests/visual/fake-claude-visual.py`,
//!   the reply is a question, so the Mono waits for you.
//!
//! Like the other fixtures, these only write into `--dev-data`.
use solar_core::{
    agent::{AccessMode, Settings},
    mono::{self, Message, Roster},
    store::Store,
};

#[derive(Default)]
pub(crate) struct MonosFixture {
    pub count: usize,
    pub open_first: bool,
    pub first_message: Option<String>,
}

impl MonosFixture {
    pub(crate) fn requested(&self) -> bool {
        self.count > 0
    }

    /// Seeds the Monos and returns the workspace state to start from, with
    /// the first Mono open when asked.
    pub(crate) fn seed(
        &self,
        db: &Store,
        cwd: &str,
        saved: Option<String>,
    ) -> Result<Option<String>, String> {
        let mut roster = Roster::load(db)?;
        let mut first = None;
        for n in 0..self.count {
            let id = roster.create(vec![cwd.to_string()]).id.clone();
            let label = roster.get(&id).map(|m| m.label()).unwrap_or_default();
            let session = db.create("claude", cwd)?;
            db.title(session.id, &label)?;
            db.configure_agent(
                session.id,
                "claude",
                &Settings {
                    access: AccessMode::Auto,
                    effort: Some("low".into()),
                    ..Default::default()
                },
            )?;
            roster.hidden_sessions.push(session.id);
            let Some(mono) = roster.get_mut(&id) else {
                continue;
            };
            mono.session_id = Some(session.id);
            if n == 0 {
                if let Some(text) = &self.first_message {
                    mono.outbox.push(Message {
                        id: mono::new_id(),
                        text: text.clone(),
                        sent_at: None,
                        internal: false,
                        error: None,
                        attachments: Vec::new(),
                    });
                }
                first = Some(id);
            }
        }
        roster.save(db)?;
        let Some(first) = first.filter(|_| self.open_first) else {
            return Ok(saved);
        };
        // The shell restores the open Mono from the project's focused tab.
        let mut state = saved
            .as_deref()
            .and_then(|raw| serde_json::from_str::<serde_json::Value>(raw).ok())
            .filter(serde_json::Value::is_object)
            .unwrap_or_else(|| serde_json::json!({}));
        let key = format!(
            "{}\0{}",
            solar_core::files::path_key(cwd),
            solar_core::files::path_key(cwd)
        );
        state["project"] = cwd.into();
        state["scope_focus"] = serde_json::json!({
            key: { "Mono": { "id": first, "project": cwd, "worktree": cwd } }
        });
        let state = state.to_string();
        db.save_ui_state(&state)?;
        Ok(Some(state))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeds_monos_with_their_chats_and_opens_the_first_one() {
        let dir = std::env::temp_dir().join(format!("solar-monos-fixture-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let db = Store::open_solar(&dir.join("sessions.db")).unwrap();
        let fixture = MonosFixture {
            count: 3,
            open_first: true,
            first_message: Some("Ask me which folder to audit first.".into()),
        };
        let state = fixture.seed(&db, "/tmp/project", None).unwrap().unwrap();
        let roster = Roster::load(&db).unwrap();
        assert_eq!(roster.monos.len(), 3);
        assert!(roster.monos.iter().all(|m| m.session_id.is_some()));
        assert_eq!(roster.hidden_sessions.len(), 3);
        assert_eq!(roster.monos[0].outbox.len(), 1);
        assert!(roster.monos[1].outbox.is_empty());
        let state: serde_json::Value = serde_json::from_str(&state).unwrap();
        let focus = state["scope_focus"].as_object().unwrap();
        assert_eq!(
            focus.values().next().unwrap()["Mono"]["id"],
            roster.monos[0].id.as_str()
        );
        assert_eq!(
            db.ui_state().unwrap().as_deref(),
            Some(state.to_string().as_str())
        );
        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
