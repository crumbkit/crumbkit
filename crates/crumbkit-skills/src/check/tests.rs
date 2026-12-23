use std::fs;
use std::path::PathBuf;

use crumbkit::RowReports;
use tempfile::TempDir;

use super::{CheckRow, Checked, SKILLS_CHECK, SkillsCheck, check_in};
use crate::skill::Skill;
use crate::targets::agent_dirs;
use crate::testing::{LENDING, write};

const TEXT: &str =
    "---\nname: shelf\ndescription: Browse the catalogue.\n---\n\nRun `shelf books list`.\n";

const SKILL: Skill = Skill::new("shelf", "0.3.0", TEXT);

/// A temporary home with `.claude/skills` and `.agents/skills`.
struct Home {
    dir: TempDir,
    agent_dirs: Option<Vec<PathBuf>>,
}

impl Home {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        for path in [".claude", ".claude/skills", ".agents", ".agents/skills"] {
            fs::create_dir(dir.path().join(path)).unwrap();
        }
        let agent_dirs = agent_dirs(Some(dir.path().to_owned()), None);
        Self { dir, agent_dirs }
    }

    fn skills(&self, agent: &str) -> PathBuf {
        self.dir.path().join(agent).join("skills")
    }

    /// Writes `text` as the copy in the skills directory of `agent`.
    fn put(&self, agent: &str, text: &str) {
        let folder = self.skills(agent).join("shelf");
        fs::create_dir(&folder).unwrap();
        write(&folder.join("SKILL.md"), text);
    }

    fn check(&self) -> Vec<CheckRow> {
        self.check_skill(&SKILL)
    }

    fn check_skill(&self, skill: &Skill) -> Vec<CheckRow> {
        check_in(
            std::slice::from_ref(skill),
            self.agent_dirs.clone(),
            &SkillsCheck::default(),
        )
        .rows()
        .to_vec()
    }

    /// Writes `text` as the file `name` in the skill's folder of `agent`.
    fn put_file(&self, agent: &str, name: &str, text: &str) {
        write(&self.skills(agent).join("shelf").join(name), text);
    }
}

/// shelf's skill with a reference file beside its `SKILL.md`.
const WITH_FILES: Skill =
    Skill::new("shelf", "0.3.0", TEXT).files(&[("REFERENCE.md", "# Reference\n")]);

fn states(rows: &[CheckRow]) -> Vec<Checked> {
    rows.iter().map(|row| row.state).collect()
}

#[test]
fn check_lists_a_missing_copy_before_a_current_one() {
    let home = Home::new();
    home.put(".agents", &SKILL.installed());

    let rows = home.check();

    assert_eq!(states(&rows), [Checked::Missing, Checked::Current]);
    assert_eq!(rows[0].dirs, [home.skills(".claude").display().to_string()]);
}

#[test]
fn rows_sorted_by_reports_problem_list_the_rows_that_report_one_first() {
    let home = Home::new();
    home.put(".claude", &SKILL.installed());

    let rows = home.check();

    assert_eq!(states(&rows), [Checked::Missing, Checked::Current]);
    assert!(rows[0].reports_problem());
    assert!(!rows[1].reports_problem());
}

#[test]
fn a_copy_from_another_version_differs_and_names_that_version() {
    let home = Home::new();
    home.put(".claude", &SKILL.installed());
    home.put(".agents", &Skill::new("shelf", "0.2.0", TEXT).installed());

    let rows = home.check();

    assert_eq!(states(&rows), [Checked::Differs, Checked::Current]);
    assert_eq!(rows[0].reason.as_deref(), Some("written by shelf 0.2.0"));
}

#[test]
fn a_copy_that_install_did_not_write_differs_and_names_force() {
    let home = Home::new();
    home.put(".claude", &SKILL.installed());
    home.put(".agents", TEXT);

    let rows = home.check();

    assert_eq!(states(&rows), [Checked::Differs, Checked::Current]);
    assert_eq!(
        rows[0].reason.as_deref(),
        Some("not written by shelf skills install; install --force replaces it")
    );
}

#[test]
fn a_file_where_the_folder_belongs_is_unreadable() {
    let home = Home::new();
    home.put(".claude", &SKILL.installed());
    write(&home.skills(".agents").join("shelf"), "a file");

    let rows = home.check();

    assert_eq!(states(&rows), [Checked::Unreadable, Checked::Current]);
}

#[test]
fn every_current_copy_reports_no_problem() {
    let home = Home::new();
    home.put(".claude", &SKILL.installed());
    home.put(".agents", &SKILL.installed());

    let listing = check_in(&[SKILL], home.agent_dirs.clone(), &SkillsCheck::default());

    assert_eq!(states(listing.rows()), [Checked::Current, Checked::Current]);
    assert!(!listing.rows().iter().any(RowReports::reports_problem));
}

#[test]
fn no_home_checks_nothing_and_has_no_note_of_its_own() {
    let listing = check_in(&[SKILL], None, &SkillsCheck::default());

    assert_eq!(listing.rows(), []);
    assert_eq!(listing.get_note(), None);
}

#[test]
fn a_named_dir_that_does_not_exist_is_missing() {
    let home = Home::new();

    let rows = check_in(
        &[SKILL],
        home.agent_dirs.clone(),
        &SkillsCheck {
            dir: Some(home.dir.path().join("missing")),
        },
    )
    .rows()
    .to_vec();

    assert_eq!(states(&rows), [Checked::Missing]);
    assert_eq!(
        rows[0].reason.as_deref(),
        Some("the directory does not exist")
    );
}

#[cfg(unix)]
#[test]
fn a_claude_dir_that_links_to_the_agents_dir_is_one_row() {
    let home = Home::new();
    fs::remove_dir(home.skills(".claude")).unwrap();
    crate::testing::link(&home.skills(".agents"), &home.skills(".claude"));
    home.put(".agents", &SKILL.installed());

    let rows = home.check();

    assert_eq!(states(&rows), [Checked::Current]);
    assert_eq!(rows[0].dirs.len(), 2);
}

#[cfg(unix)]
#[test]
fn a_tool_folder_that_links_elsewhere_is_linked_and_no_problem() {
    let home = Home::new();
    home.put(".claude", &SKILL.installed());
    let source = home.dir.path().join("source");
    fs::create_dir(&source).unwrap();
    write(&source.join("SKILL.md"), TEXT);
    crate::testing::link(&source, &home.skills(".agents").join("shelf"));

    let rows = home.check();

    assert_eq!(states(&rows), [Checked::Current, Checked::Linked]);
    let real = fs::canonicalize(&source).unwrap();
    assert_eq!(
        rows[1].reason.as_deref(),
        Some(format!("linked to {}", real.display()).as_str())
    );
    assert!(!rows.iter().any(RowReports::reports_problem));
}

#[cfg(unix)]
#[test]
fn a_tool_folder_that_links_to_an_older_copy_install_wrote_differs() {
    let home = Home::new();
    home.put(".claude", &Skill::new("shelf", "0.2.0", TEXT).installed());
    crate::testing::link(
        &home.skills(".claude").join("shelf"),
        &home.skills(".agents").join("shelf"),
    );

    let rows = home.check();

    assert_eq!(states(&rows), [Checked::Differs]);
    assert_eq!(rows[0].dirs.len(), 2);
}

#[cfg(unix)]
#[test]
fn a_broken_tool_link_is_linked_and_no_problem() {
    let home = Home::new();
    home.put(".claude", &SKILL.installed());
    crate::testing::link(
        &home.dir.path().join("gone"),
        &home.skills(".agents").join("shelf"),
    );

    let rows = home.check();

    assert_eq!(states(&rows), [Checked::Current, Checked::Linked]);
}

#[test]
fn the_checked_in_schema_matches_the_check_document_schema() {
    let generated = crumbkit::schemas::document_schema(SKILLS_CHECK);
    let generated = serde_json::to_string_pretty(&generated).unwrap() + "\n";
    let checked_in = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/schemas/skills-check-v1.json"
    ));

    assert_eq!(
        checked_in, generated,
        "schemas/skills-check-v1.json differs from the generated schema; replace the file with the generated schema"
    );
}

#[test]
fn the_skills_documents_are_marked_as_crumbkit_s_own() {
    assert!(SKILLS_CHECK.is_built_in());
    assert!(crate::SKILLS_INSTALL.is_built_in());
    assert!(crate::SKILLS_PRINT.is_built_in());
}

#[test]
fn a_copy_with_every_file_of_the_skill_is_current() {
    let home = Home::new();
    for agent in [".claude", ".agents"] {
        home.put(agent, &WITH_FILES.installed());
        home.put_file(agent, "REFERENCE.md", "# Reference\n");
    }

    let rows = home.check_skill(&WITH_FILES);

    assert_eq!(states(&rows), [Checked::Current, Checked::Current]);
}

#[test]
fn a_copy_without_one_of_the_skill_s_files_is_missing_and_names_the_file() {
    let home = Home::new();
    home.put(".claude", &WITH_FILES.installed());
    home.put(".agents", &WITH_FILES.installed());
    home.put_file(".agents", "REFERENCE.md", "# Reference\n");

    let rows = home.check_skill(&WITH_FILES);

    assert_eq!(states(&rows), [Checked::Missing, Checked::Current]);
    assert_eq!(rows[0].reason.as_deref(), Some("REFERENCE.md is missing"));
}

#[test]
fn a_copy_whose_file_holds_other_text_differs_and_names_the_file() {
    let home = Home::new();
    home.put(".claude", &WITH_FILES.installed());
    home.put_file(".claude", "REFERENCE.md", "edited\n");
    home.put(".agents", &WITH_FILES.installed());
    home.put_file(".agents", "REFERENCE.md", "# Reference\n");

    let rows = home.check_skill(&WITH_FILES);

    assert_eq!(states(&rows), [Checked::Differs, Checked::Current]);
    assert_eq!(
        rows[0].reason.as_deref(),
        Some("REFERENCE.md differs from this binary's")
    );
}

#[test]
fn check_reports_each_skill_and_lists_the_missing_one_before_the_current_one() {
    let home = Home::new();
    home.put(".agents", &SKILL.installed());

    let rows = check_in(
        &[SKILL, LENDING],
        home.agent_dirs.clone(),
        &SkillsCheck {
            dir: Some(home.skills(".agents")),
        },
    )
    .rows()
    .to_vec();

    assert_eq!(states(&rows), [Checked::Missing, Checked::Current]);
    assert_eq!(rows[0].skill, "shelf-lending");
    assert_eq!(rows[1].skill, "shelf");
}

#[test]
fn a_named_dir_that_does_not_exist_is_missing_once_for_each_skill() {
    let home = Home::new();

    let rows = check_in(
        &[SKILL, LENDING],
        home.agent_dirs.clone(),
        &SkillsCheck {
            dir: Some(home.dir.path().join("missing")),
        },
    )
    .rows()
    .to_vec();

    assert_eq!(states(&rows), [Checked::Missing, Checked::Missing]);
    assert_eq!(rows[0].skill, "shelf");
    assert_eq!(rows[1].skill, "shelf-lending");
}

#[test]
fn the_checked_in_full_schema_matches_the_check_document_with_every_field() {
    let generated = crumbkit::schemas::full_document_schema(SKILLS_CHECK);
    let generated = serde_json::to_string_pretty(&generated).unwrap() + "\n";
    let checked_in = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/schemas/full/skills-check-v1.json"
    ));

    assert_eq!(
        checked_in, generated,
        "schemas/full/skills-check-v1.json differs from the generated schema; replace the file with the generated schema"
    );
}
