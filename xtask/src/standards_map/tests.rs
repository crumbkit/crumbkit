//! Tests for the standards-map decision, its stops and its rewrite of the
//! adoption map, and one run of the command on a temporary repository.

use super::{Adopted, Stop, Version, adopted, decide, index_differences, rewrite_map};
use super::{Step, groups_commit, rules_unchanged, workspace_version};

const OLD: &str = "1111111111111111111111111111111111111111";
const NEW: &str = "2222222222222222222222222222222222222222";

fn v(major: u64, minor: u64, patch: u64) -> Version {
    Version {
        major,
        minor,
        patch,
    }
}

fn map(version: &str, commit: &str) -> String {
    format!(
        "# A comment that names standards = {{ version }}.\n\
         schema = \"crumbkit/adoption/v1\"\n\
         standards = {{ version = \"{version}\", commit = \"{commit}\" }}\n\
         \n\
         profiles = [\"crumbkit\"]\n"
    )
}

fn adopted_at(version: Version, commit: &str) -> Adopted {
    Adopted {
        version,
        commit: commit.to_owned(),
    }
}

#[test]
fn the_map_s_standards_line_gives_its_version_and_commit() {
    assert_eq!(adopted(&map("0.6.9", OLD)), Ok(adopted_at(v(0, 6, 9), OLD)));
}

#[test]
fn a_map_without_one_standards_line_is_refused() {
    assert!(adopted("schema = \"crumbkit/adoption/v1\"\n").is_err());
    let twice = format!("{}{}", map("0.6.9", OLD), map("0.6.9", OLD));
    assert!(adopted(&twice).is_err());
}

#[test]
fn a_standards_line_whose_commit_is_not_forty_hex_digits_is_refused() {
    assert!(adopted(&map("0.6.9", "d7f32a29")).is_err());
}

#[test]
fn the_workspace_version_is_read_from_the_workspace_package_table() {
    let cargo = "[workspace]\nmembers = []\n\n[workspace.package]\nversion = \"0.6.10\"\nedition = \"2024\"\n\n[workspace.dependencies]\nclap = { version = \"4\" }\n";
    assert_eq!(workspace_version(cargo), Ok(v(0, 6, 10)));
}

#[test]
fn a_cargo_toml_without_a_workspace_version_is_refused() {
    assert!(workspace_version("[package]\nversion = \"0.6.10\"\n").is_err());
}

#[test]
fn the_index_gives_its_groups_commit() {
    let index =
        format!("schema = \"trew/index/v2\"\ncommit = \"{OLD}\"\ngroups_commit = \"{NEW}\"\n");
    assert_eq!(groups_commit(&index), Ok(NEW.to_owned()));
}

#[test]
fn a_map_that_already_names_the_workspace_version_needs_nothing() {
    assert_eq!(
        decide(&adopted_at(v(0, 6, 10), OLD), v(0, 6, 10), Some(NEW)),
        Ok(Step::Current(v(0, 6, 10)))
    );
}

#[test]
fn a_missing_tag_needs_nothing_yet() {
    assert_eq!(
        decide(&adopted_at(v(0, 6, 9), OLD), v(0, 6, 10), None),
        Ok(Step::Untagged(v(0, 6, 10)))
    );
}

#[test]
fn a_map_one_release_behind_with_the_tag_present_moves_to_the_tag_commit() {
    assert_eq!(
        decide(&adopted_at(v(0, 6, 9), OLD), v(0, 6, 10), Some(NEW)),
        Ok(Step::Move {
            from: adopted_at(v(0, 6, 9), OLD),
            to: adopted_at(v(0, 6, 10), NEW),
        })
    );
}

#[test]
fn a_map_later_than_the_workspace_stops() {
    assert_eq!(
        decide(&adopted_at(v(0, 6, 11), OLD), v(0, 6, 10), Some(NEW)),
        Err(Stop::MapAhead {
            adopted: v(0, 6, 11),
            workspace: v(0, 6, 10),
        })
    );
}

#[test]
fn an_empty_diff_of_the_rules_lets_the_map_move() {
    let from = adopted_at(v(0, 6, 9), OLD);
    let to = adopted_at(v(0, 6, 10), NEW);
    assert_eq!(rules_unchanged(&from, &to, Vec::new()), Ok(()));
}

#[test]
fn a_non_empty_diff_stops_and_the_message_names_each_path() {
    let from = adopted_at(v(0, 6, 9), OLD);
    let to = adopted_at(v(0, 6, 10), NEW);
    let paths = vec![
        "profiles/crumbkit.md".to_owned(),
        "baseline/clippy/durable.toml".to_owned(),
    ];
    let stop = rules_unchanged(&from, &to, paths).expect_err("the rules changed");
    let message = stop.to_string();
    assert!(message.contains("profiles/crumbkit.md"), "{message}");
    assert!(
        message.contains("baseline/clippy/durable.toml"),
        "{message}"
    );
    assert!(message.contains("0.6.10"), "{message}");
    assert!(message.contains("a person"), "{message}");
}

#[test]
fn an_index_that_differs_only_in_its_commit_line_has_no_differences() {
    let old = format!(
        "schema = \"trew/index/v2\"\ncommit = \"{OLD}\"\n\n[rules]\n\"KIT-1\" = \"interface\"\n"
    );
    let new = old.replace(OLD, NEW);
    assert_eq!(index_differences(&old, &new), Vec::<String>::new());
}

#[test]
fn an_index_with_another_changed_line_names_that_line() {
    let old = format!("commit = \"{OLD}\"\n\"KIT-1\" = \"interface\"\n");
    let new = format!("commit = \"{NEW}\"\n\"KIT-1\" = \"testing\"\n");
    let differences = index_differences(&old, &new);
    assert_eq!(differences.len(), 2, "{differences:?}");
    assert!(
        differences[0].contains("\"KIT-1\" = \"interface\""),
        "{differences:?}"
    );
    assert!(
        differences[1].contains("\"KIT-1\" = \"testing\""),
        "{differences:?}"
    );
}

#[test]
fn an_index_with_a_line_more_names_the_extra_line() {
    let old = format!("commit = \"{OLD}\"\n");
    let new = format!("commit = \"{NEW}\"\n\"KIT-8\" = \"testing\"\n");
    let differences = index_differences(&old, &new);
    assert_eq!(differences.len(), 1, "{differences:?}");
    assert!(differences[0].contains("KIT-8"), "{differences:?}");
}

#[test]
fn the_rewrite_changes_only_the_standards_line() {
    let before = map("0.6.9", OLD);
    let after = rewrite_map(&before, &adopted_at(v(0, 6, 10), NEW)).unwrap();
    assert_eq!(after, map("0.6.10", NEW));
    let changed: Vec<(&str, &str)> = before
        .lines()
        .zip(after.lines())
        .filter(|(old, new)| old != new)
        .collect();
    assert_eq!(changed.len(), 1, "{changed:?}");
    assert!(changed[0].0.starts_with("standards = "), "{changed:?}");
}

#[test]
fn every_stop_says_that_a_person_must_write_the_pull_request() {
    let stops = [
        Stop::MapAhead {
            adopted: v(0, 6, 11),
            workspace: v(0, 6, 10),
        },
        Stop::IndexNotReproduced {
            from: adopted_at(v(0, 6, 9), OLD),
        },
        Stop::IndexChanged {
            to: adopted_at(v(0, 6, 10), NEW),
            lines: vec!["+ \"KIT-8\" = \"testing\"".to_owned()],
        },
    ];
    for stop in stops {
        let message = stop.to_string();
        assert!(message.contains("a person"), "{message}");
    }
}

/// One run of the command on a temporary repository with two tags, with a
/// stand-in for trew's write-index. It needs `sh` and `git`, so it runs on
/// Unix only, where CI runs the release workflow.
#[cfg(unix)]
#[expect(
    clippy::disallowed_methods,
    reason = "the tests build a temporary repository with git and write its files; each git run ends by itself and has no deadline of its own (KIT-PROC-1)"
)]
mod run {
    use std::path::{Path, PathBuf};
    use std::process::Command;

    use super::super::run::move_standards_map;
    use super::super::{Outcome, Stop, Version};

    /// A stand-in for trew's scripts/write-index. It takes the same
    /// arguments, reads the standard's clone and the standards clone under
    /// `<dir>` at the given commits, and prints an index that names both
    /// commits and holds the standard's `profiles/rules.txt`.
    const WRITE_INDEX: &str = r#"#!/bin/sh
set -eu
dir=$1
groups=${2#standards=}
commit=${3#crumbkit=}
git -C "$dir/standards" cat-file -e "$groups^{commit}"
echo "schema = \"trew/index/v2\""
echo "commit = \"$commit\""
echo "groups_commit = \"$groups\""
echo
echo "[rules]"
git -C "$dir/crumbkit" show "$commit:profiles/rules.txt"
"#;

    fn git(dir: &Path, args: &[&str]) -> String {
        let output = Command::new("git")
            .args([
                "-c",
                "user.name=test",
                "-c",
                "user.email=test@example.invalid",
                "-c",
                "commit.gpgsign=false",
                "-c",
                "tag.gpgsign=false",
                "-c",
                "init.defaultBranch=main",
            ])
            .args(args)
            .current_dir(dir)
            .output()
            .unwrap();
        assert!(output.status.success(), "git {args:?}: {output:?}");
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    }

    fn write(dir: &Path, path: &str, contents: &str) {
        let path = dir.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, contents).unwrap();
    }

    fn cargo_toml(version: &str) -> String {
        format!("[workspace]\nmembers = []\n\n[workspace.package]\nversion = \"{version}\"\n")
    }

    fn map(version: &str, commit: &str) -> String {
        format!(
            "schema = \"crumbkit/adoption/v1\"\nstandards = {{ version = \"{version}\", commit = \"{commit}\" }}\n"
        )
    }

    fn index(commit: &str, groups: &str, rules: &str) -> String {
        format!(
            "schema = \"trew/index/v2\"\ncommit = \"{commit}\"\ngroups_commit = \"{groups}\"\n\n[rules]\n{rules}"
        )
    }

    struct Fixture {
        _temp: tempfile::TempDir,
        root: PathBuf,
        trew: PathBuf,
        standards: PathBuf,
        first: String,
        second: String,
        groups: String,
    }

    /// Builds a repository whose tag v0.1.0 holds profiles, and whose tag
    /// v0.2.0, the head, raises the workspace to 0.2.0 while the map still
    /// names 0.1.0. `second_rules` is the second commit's
    /// `profiles/rules.txt`.
    fn fixture(second_rules: &str) -> Fixture {
        let temp = tempfile::tempdir().unwrap();
        let base = temp.path().canonicalize().unwrap();

        let standards = base.join("standards");
        std::fs::create_dir_all(&standards).unwrap();
        git(&standards, &["init", "-q"]);
        write(&standards, "groups.toml", "[[group]]\n");
        git(&standards, &["add", "."]);
        git(&standards, &["commit", "-q", "-m", "groups"]);
        let groups = git(&standards, &["rev-parse", "HEAD"]);

        let trew = base.join("trew");
        write(&trew, "scripts/write-index", WRITE_INDEX);

        let root = base.join("crumbkit");
        std::fs::create_dir_all(&root).unwrap();
        git(&root, &["init", "-q"]);
        write(&root, ".gitignore", "/target\n");
        write(&root, "Cargo.toml", &cargo_toml("0.1.0"));
        write(&root, "profiles/rules.txt", "\"KIT-1\" = \"interface\"\n");
        git(&root, &["add", "."]);
        git(&root, &["commit", "-q", "-m", "0.1.0"]);
        git(&root, &["tag", "v0.1.0"]);
        let first = git(&root, &["rev-parse", "HEAD"]);

        write(&root, "Cargo.toml", &cargo_toml("0.2.0"));
        write(&root, "crumbkit-standards.toml", &map("0.1.0", &first));
        write(
            &root,
            "standards/crumbkit.toml",
            &index(&first, &groups, "\"KIT-1\" = \"interface\"\n"),
        );
        write(&root, "profiles/rules.txt", second_rules);
        git(&root, &["add", "."]);
        git(&root, &["commit", "-q", "-m", "0.2.0"]);
        git(&root, &["tag", "v0.2.0"]);
        let second = git(&root, &["rev-parse", "HEAD"]);

        Fixture {
            _temp: temp,
            root,
            trew,
            standards,
            first,
            second,
            groups,
        }
    }

    fn read(root: &Path, path: &str) -> String {
        std::fs::read_to_string(root.join(path)).unwrap()
    }

    #[test]
    fn the_command_moves_the_map_and_the_index_to_the_tag_of_the_workspace_version() {
        let fixture = fixture("\"KIT-1\" = \"interface\"\n");

        let outcome = move_standards_map(&fixture.root, &fixture.trew, &fixture.standards).unwrap();

        let version = Version {
            major: 0,
            minor: 2,
            patch: 0,
        };
        assert_eq!(outcome, Outcome::Moved(version));
        assert_eq!(
            read(&fixture.root, "crumbkit-standards.toml"),
            map("0.2.0", &fixture.second)
        );
        assert_eq!(
            read(&fixture.root, "standards/crumbkit.toml"),
            index(
                &fixture.second,
                &fixture.groups,
                "\"KIT-1\" = \"interface\"\n"
            )
        );
        let changed = git(&fixture.root, &["diff", "--name-only"]);
        assert_eq!(changed, "crumbkit-standards.toml\nstandards/crumbkit.toml");

        let again = move_standards_map(&fixture.root, &fixture.trew, &fixture.standards).unwrap();
        assert_eq!(again, Outcome::Current(version));
    }

    #[test]
    fn the_command_stops_and_changes_nothing_when_the_profiles_changed() {
        let fixture = fixture("\"KIT-1\" = \"interface\"\n\"KIT-2\" = \"testing\"\n");

        let outcome = move_standards_map(&fixture.root, &fixture.trew, &fixture.standards).unwrap();

        let Outcome::Stopped(Stop::RulesChanged { paths, .. }) = outcome else {
            panic!("the command did not stop on the changed profiles: {outcome:?}");
        };
        assert_eq!(paths, ["profiles/rules.txt"]);
        assert_eq!(git(&fixture.root, &["status", "--porcelain"]), "");
        assert_eq!(
            read(&fixture.root, "crumbkit-standards.toml"),
            map("0.1.0", &fixture.first)
        );
    }

    #[test]
    fn the_command_stops_when_write_index_does_not_reproduce_the_committed_index() {
        let fixture = fixture("\"KIT-1\" = \"interface\"\n");
        write(
            &fixture.root,
            "standards/crumbkit.toml",
            &index(&fixture.first, &fixture.groups, "\"KIT-1\" = \"edited\"\n"),
        );

        let outcome = move_standards_map(&fixture.root, &fixture.trew, &fixture.standards).unwrap();

        assert!(
            matches!(outcome, Outcome::Stopped(Stop::IndexNotReproduced { .. })),
            "{outcome:?}"
        );
    }
}
