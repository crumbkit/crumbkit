//! Agent detection: which coding agent runs the tool, if any.
//!
//! [`detect`] is the one place where crumbkit reads the variables and files
//! that mark a coding agent (RUST-4). crumbkit asks it whether a person can
//! answer a question (ADR-0043), crumbkit-usage asks it for the usage log's
//! `caller`, and a tool built on crumbkit asks it instead of reading `AGENT`,
//! `CLAUDECODE` or any other agent variable itself (ADR-0267).

use std::path::Path;

#[cfg(test)]
mod tests;

/// A coding agent that runs the process, as [`detect`] finds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Agent {
    /// The agent's id from is-ai-agent, such as `claude-code`.
    id: &'static str,
    /// The agent's session id, when the agent sets one.
    session: Option<String>,
}

impl Agent {
    /// Returns an agent with the id `id`, such as `claude-code`, and the
    /// session id `session`. It exists so that a test can pass a known agent
    /// to the code that branches on one; a running tool calls [`detect`].
    #[must_use]
    pub fn new(id: &'static str, session: Option<String>) -> Self {
        Self { id, session }
    }

    /// Returns the agent's id from is-ai-agent, such as `claude-code` or
    /// `cursor`.
    #[must_use]
    pub fn id(&self) -> &'static str {
        self.id
    }

    /// Returns the agent's session id, or `None` when the agent sets none.
    #[must_use]
    pub fn session(&self) -> Option<&str> {
        self.session.as_deref()
    }
}

/// Returns the coding agent that runs this process, or `None` when no agent
/// is detected.
///
/// It reads the variables that is-ai-agent reads, such as `AGENT`,
/// `AI_AGENT` and the variables that each agent sets, and checks the files
/// that mark an agent. A test that runs a tool's binary controls the answer
/// through the child's environment, such as `AGENT=claude-code`.
///
/// ```
/// match crumbkit::agent::detect() {
///     Some(agent) => println!("run by {}", agent.id()),
///     None => println!("no coding agent detected"),
/// }
/// ```
#[must_use]
pub fn detect() -> Option<Agent> {
    #[expect(
        clippy::disallowed_methods,
        reason = "the agent module owns the environment reads that detect a coding agent"
    )]
    let env = |name: &str| std::env::var(name).ok();
    detect_from(env, |path| Path::new(path).exists())
}

/// Returns the coding agent that the environment `env` and the file check
/// `exists` describe, as [`detect`] reads them.
fn detect_from(
    env: impl Fn(&str) -> Option<String>,
    exists: impl Fn(&str) -> bool,
) -> Option<Agent> {
    is_ai_agent::detect_with(env, exists).map(|agent| Agent {
        id: agent.id.as_str(),
        session: agent.session_id,
    })
}

/// Reports whether a person can answer a question: standard input and
/// standard error are both terminals, which `terminals` reports, and no
/// coding agent runs the tool, which `agent` reports. `agent` runs only when
/// both are terminals, so a run without a terminal reads no environment.
pub(crate) fn person_can_answer(terminals: bool, agent: impl FnOnce() -> bool) -> bool {
    terminals && !agent()
}
