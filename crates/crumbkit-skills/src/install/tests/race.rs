//! Tests of a file that something else writes between install's read of a
//! path and its write there.

use std::path::{Path, PathBuf};

use super::{Home, Installed, SKILL, SkillsInstall, WITH_FILES, installed, read, states};
use crate::install::guard;
use crate::skill::Skill;
use crate::testing::write;

/// Makes the next write of install to the file named `name` find `text`
/// there, written just before it.
fn interrupt_at(name: &'static str, text: &'static str) {
    guard::interrupt(move |path: &Path| {
        if path.file_name().is_some_and(|file| file == name) {
            write(path, text);
        }
    });
}

fn agents(home: &Home) -> PathBuf {
    let agents = home.mkdir(".agents/skills");
    std::fs::create_dir(agents.join("shelf")).unwrap();
    agents
}

#[test]
fn install_skips_a_skill_file_that_appears_after_it_found_none_and_leaves_that_file() {
    let home = Home::new();
    let agents = agents(&home);
    interrupt_at("SKILL.md", "a person's skill\n");

    let rows = home.install(&SkillsInstall::default());

    assert_eq!(states(&rows), [Installed::Skipped]);
    assert_eq!(
        rows[0].reason.as_deref(),
        Some("created by something else during install")
    );
    assert_eq!(installed(&agents), "a person's skill\n");
}

#[test]
fn install_skips_its_own_skill_file_that_changes_after_it_read_it_and_leaves_that_file() {
    let home = Home::new();
    let agents = agents(&home);
    home.install_skill(
        &Skill::new("shelf", "0.2.0", super::TEXT),
        &SkillsInstall::default(),
    );
    interrupt_at("SKILL.md", "a person's skill\n");

    let rows = home.install_skill(&SKILL, &SkillsInstall::default());

    assert_eq!(states(&rows), [Installed::Skipped]);
    assert_eq!(
        rows[0].reason.as_deref(),
        Some("changed by something else during install")
    );
    assert_eq!(installed(&agents), "a person's skill\n");
}

#[test]
fn install_skips_a_file_beside_the_skill_that_appears_after_it_found_none() {
    let home = Home::new();
    let agents = agents(&home);
    interrupt_at("REFERENCE.md", "a person's notes\n");

    let rows = home.install_skill(&WITH_FILES, &SkillsInstall::default());

    assert_eq!(states(&rows), [Installed::Skipped]);
    assert_eq!(
        rows[0].reason.as_deref(),
        Some("created by something else during install")
    );
    assert_eq!(read(&agents, "REFERENCE.md"), "a person's notes\n");
    assert!(!agents.join("shelf/SKILL.md").exists());
}

#[test]
fn install_skips_a_file_beside_its_own_skill_file_that_appears_after_it_found_none() {
    let home = Home::new();
    let agents = agents(&home);
    home.install_skill(&WITH_FILES, &SkillsInstall::default());
    std::fs::remove_file(agents.join("shelf/REFERENCE.md")).unwrap();
    interrupt_at("REFERENCE.md", "a person's notes\n");

    let rows = home.install_skill(&WITH_FILES, &SkillsInstall::default());

    assert_eq!(states(&rows), [Installed::Skipped]);
    assert_eq!(
        rows[0].reason.as_deref(),
        Some("created by something else during install")
    );
    assert_eq!(read(&agents, "REFERENCE.md"), "a person's notes\n");
    assert_eq!(installed(&agents), WITH_FILES.installed());
}
