use std::cell::Cell;

use super::{Agent, detect_from, person_can_answer};

/// Returns an environment that holds only `pairs`.
fn env(pairs: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
    move |name| {
        pairs
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| (*value).to_owned())
    }
}

#[test]
fn an_agent_named_in_the_environment_is_detected_with_its_id_and_session() {
    let agent = detect_from(
        env(&[("CLAUDECODE", "1"), ("CLAUDE_CODE_SESSION_ID", "s-1")]),
        |_| false,
    );

    assert_eq!(
        agent,
        Some(Agent::new("claude-code", Some("s-1".to_owned())))
    );
}

#[test]
fn no_agent_is_detected_when_the_environment_names_none() {
    assert_eq!(detect_from(env(&[]), |_| false), None);
}

#[test]
fn an_agent_built_for_a_test_gives_back_its_id_and_session() {
    let agent = Agent::new("claude-code", Some("s-1".to_owned()));

    assert_eq!(agent.id(), "claude-code");
    assert_eq!(agent.session(), Some("s-1"));
    assert_eq!(Agent::new("cursor", None).session(), None);
}

#[test]
fn a_person_can_answer_at_two_terminals_without_an_agent() {
    assert!(person_can_answer(true, || false));
}

#[test]
fn nobody_can_answer_when_an_agent_runs_the_tool_at_two_terminals() {
    assert!(!person_can_answer(true, || true));
}

#[test]
fn without_terminals_nobody_can_answer_and_the_agent_check_never_runs() {
    let checked = Cell::new(false);

    let answer = person_can_answer(false, || {
        checked.set(true);
        false
    });

    assert!(!answer);
    assert!(!checked.get());
}
