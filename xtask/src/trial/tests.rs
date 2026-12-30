//! Tests for the release trial's decisions: the published crates, the
//! rewrite of the app's requirements, the patch, the release versions and
//! the summary.

use std::path::PathBuf;

use super::{
    COMMANDS, Crate, Screen, Side, Trial, add_patch, breaking, diff, last_release, members,
    published, rewrite, unrewritten, workspace_version,
};

/// Returns crates with these names, each in a folder under `/ck`.
fn crates(names: &[&str]) -> Vec<Crate> {
    names
        .iter()
        .map(|name| Crate {
            name: (*name).to_owned(),
            dir: PathBuf::from(format!("/ck/crates/{name}")),
        })
        .collect()
}

/// A trial app's library manifest in each form that the rewrite reads.
const APP_MANIFEST: &str = r#"[package]
name = "app"
version = "0.1.0"

[dependencies]
crumbkit = { version = "0.10.0", default-features = false, features = ["derive"] }
crumbkit-usage = "0.10.0"
crumbkit-clock.workspace = true
serde = "1"

[dependencies.crumbkit-durable]
version = "0.10.0"
default-features = false

[dev-dependencies]
crumbkit-test = { version = "0.10.0", default-features = false }

[target.'cfg(unix)'.build-dependencies]
crumbkit-process = { version = "0.10.0", features = ["git"] }
"#;

/// The crates that [`APP_MANIFEST`] names.
const APP_CRATES: [&str; 6] = [
    "crumbkit",
    "crumbkit-usage",
    "crumbkit-clock",
    "crumbkit-durable",
    "crumbkit-test",
    "crumbkit-process",
];

#[test]
fn every_crumbkit_requirement_is_pinned_exactly_to_the_trial_version() {
    let crates = crates(&APP_CRATES);
    let rewritten = rewrite(APP_MANIFEST, &crates, "0.10.1");
    assert_eq!(
        unrewritten("Cargo.toml", &rewritten, &crates, "0.10.1").unwrap(),
        Vec::<String>::new(),
        "{rewritten}"
    );
    assert!(rewritten.contains(
        r#"crumbkit = { version = "=0.10.1", default-features = false, features = ["derive"] }"#
    ));
    assert!(rewritten.contains(r#"crumbkit-usage = "=0.10.1""#));
    assert!(rewritten.contains("[dependencies.crumbkit-durable]\nversion = \"=0.10.1\""));
}

#[test]
fn the_rewrite_leaves_other_dependencies_and_workspace_inheritance_alone() {
    let rewritten = rewrite(APP_MANIFEST, &crates(&APP_CRATES), "0.10.1");
    assert!(rewritten.contains("serde = \"1\"\n"));
    assert!(rewritten.contains("crumbkit-clock.workspace = true\n"));
    assert!(rewritten.contains("[package]\nname = \"app\"\nversion = \"0.1.0\"\n"));
}

#[test]
fn a_requirement_that_the_rewrite_misses_is_named() {
    let crates = crates(&["crumbkit"]);
    // A quoted key is a form the rewrite does not read, so the check must
    // catch it.
    let manifest = "[dependencies]\n\"crumbkit\" = \"0.10.0\"\n";
    let rewritten = rewrite(manifest, &crates, "0.10.1");
    assert_eq!(
        unrewritten("Cargo.toml", &rewritten, &crates, "0.10.1").unwrap(),
        vec!["Cargo.toml [dependencies] crumbkit: 0.10.0".to_owned()]
    );
}

#[test]
fn a_renamed_crumbkit_dependency_that_the_rewrite_misses_is_named() {
    let crates = crates(&["crumbkit"]);
    let manifest = "[dependencies]\nkit = { package = \"crumbkit\", version = \"0.10.0\" }\n";
    let rewritten = rewrite(manifest, &crates, "0.10.1");
    assert_eq!(
        unrewritten("Cargo.toml", &rewritten, &crates, "0.10.1").unwrap(),
        vec!["Cargo.toml [dependencies] crumbkit: 0.10.0".to_owned()]
    );
}

#[test]
fn a_crumbkit_dependency_with_a_path_and_no_version_is_named() {
    let crates = crates(&["crumbkit"]);
    let manifest = "[dependencies]\ncrumbkit = { path = \"../crumbkit\" }\n";
    let rewritten = rewrite(manifest, &crates, "0.10.1");
    assert_eq!(
        unrewritten("Cargo.toml", &rewritten, &crates, "0.10.1").unwrap(),
        vec!["Cargo.toml [dependencies] crumbkit: no version".to_owned()]
    );
}

#[test]
fn the_workspace_dependency_table_is_rewritten_and_checked() {
    let crates = crates(&["crumbkit-clock"]);
    let manifest = "[workspace.dependencies]\ncrumbkit-clock = { version = \"0.10.0\" }\n";
    assert_eq!(
        unrewritten("Cargo.toml", manifest, &crates, "0.10.1").unwrap(),
        vec!["Cargo.toml [workspace.dependencies] crumbkit-clock: 0.10.0".to_owned()]
    );
    let rewritten = rewrite(manifest, &crates, "0.10.1");
    assert!(
        unrewritten("Cargo.toml", &rewritten, &crates, "0.10.1")
            .unwrap()
            .is_empty()
    );
}

#[test]
fn a_crate_whose_name_starts_with_another_crates_name_keeps_its_own_requirement() {
    let crates = crates(&["crumbkit"]);
    let manifest = "[dependencies]\ncrumbkit-extra = \"0.3.0\"\n";
    assert_eq!(rewrite(manifest, &crates, "0.10.1"), manifest);
}

#[test]
fn the_patch_names_every_published_crate_of_the_workspace() {
    let names = [
        "crumbkit",
        "crumbkit-codes",
        "crumbkit-derive",
        "crumbkit-signal",
    ];
    let crates = crates(&names);
    let patched = add_patch("[workspace]\nmembers = [\"app\"]\n", &crates).unwrap();
    let parsed: toml::Table = toml::from_str(&patched).unwrap();
    let patch = parsed["patch"]["crates-io"].as_table().unwrap();
    let mut patched_names: Vec<&str> = patch.keys().map(String::as_str).collect();
    patched_names.sort_unstable();
    assert_eq!(patched_names, names);
    assert_eq!(
        patch["crumbkit-codes"]["path"].as_str(),
        Some("/ck/crates/crumbkit-codes")
    );
}

#[test]
fn an_app_manifest_with_its_own_crates_io_patch_is_refused() {
    let root = "[workspace]\n\n[patch.crates-io]\nserde = { path = \"x\" }\n";
    let refused = add_patch(root, &crates(&["crumbkit"])).unwrap_err();
    assert!(refused.contains("[patch.crates-io]"), "{refused}");
}

#[test]
fn a_patch_path_with_a_quote_or_backslash_stays_one_toml_string() {
    let crates = vec![Crate {
        name: "crumbkit".to_owned(),
        dir: PathBuf::from("/a \"b\"\\c"),
    }];
    let patched = add_patch("[workspace]\n", &crates).unwrap();
    let parsed: toml::Table = toml::from_str(&patched).unwrap();
    assert_eq!(
        parsed["patch"]["crates-io"]["crumbkit"]["path"].as_str(),
        Some("/a \"b\"\\c")
    );
}

#[test]
fn a_member_that_sets_publish_false_is_left_out_and_the_others_are_kept() {
    let kept = published(
        PathBuf::from("/ck/crates/crumbkit"),
        "[package]\nname = \"crumbkit\"\n",
    )
    .unwrap();
    assert_eq!(kept.map(|krate| krate.name), Some("crumbkit".to_owned()));
    let left_out = published(
        PathBuf::from("/ck/xtask"),
        "[package]\nname = \"xtask\"\npublish = false\n",
    )
    .unwrap();
    assert_eq!(left_out, None);
}

#[test]
fn the_committed_workspace_lists_every_crate_under_crates_and_no_example() {
    let root = std::path::Path::new(crate::ROOT);
    let manifest = std::fs::read_to_string(root.join("Cargo.toml")).unwrap();
    let mut names: Vec<String> = super::run::workspace_crates(root, &manifest)
        .unwrap()
        .into_iter()
        .map(|krate| krate.name)
        .collect();
    let mut folders: Vec<String> = std::fs::read_dir(root.join("crates"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort_unstable();
    folders.sort_unstable();
    assert_eq!(names, folders);
}

#[test]
fn a_table_header_with_a_comment_is_still_read() {
    let crates = crates(&["crumbkit"]);
    let manifest = "[dependencies] # the kit\ncrumbkit = \"0.10.0\"\n";
    let rewritten = rewrite(manifest, &crates, "0.10.1");
    assert_eq!(
        rewritten,
        "[dependencies] # the kit\ncrumbkit = \"=0.10.1\"\n"
    );
}

#[test]
fn a_glob_member_is_refused() {
    let refused = members("[workspace]\nmembers = [\"crates/*\"]\n").unwrap_err();
    assert!(refused.contains("glob"), "{refused}");
}

#[test]
fn the_workspace_version_is_read_from_the_workspace_package_table() {
    let root = "[workspace]\nmembers = []\n\n[workspace.package]\nversion = \"0.10.1\"\n";
    assert_eq!(workspace_version(root).unwrap(), "0.10.1");
}

#[test]
fn the_last_release_is_the_highest_version_tag_and_not_the_last_in_text_order() {
    let tags = "v0.10.0\nv0.9.6\nv0.9.10\nnot-a-tag\nv1.0.0-rc.1x\n";
    assert_eq!(last_release(tags), Some("0.10.0".to_owned()));
    assert_eq!(last_release("v0.9.6\nv0.9.10\n"), Some("0.9.10".to_owned()));
    assert_eq!(last_release(""), None);
}

#[test]
fn a_new_minor_version_before_one_is_breaking_and_a_new_patch_version_is_not() {
    assert!(breaking("0.9.6", "0.10.0").unwrap());
    assert!(!breaking("0.10.0", "0.10.1").unwrap());
    assert!(breaking("0.0.1", "0.0.2").unwrap());
    assert!(breaking("1.4.2", "2.0.0").unwrap());
    assert!(!breaking("1.4.2", "1.5.0").unwrap());
    assert!(!breaking("0.10.0", "0.10.0").unwrap());
}

/// Returns a screen that exits with 0 and prints `output`.
fn screen(output: &str) -> Screen {
    Screen {
        code: Some(0),
        output: output.to_owned(),
    }
}

/// Returns a side that built and printed `outputs`, one per command.
fn built(version: &str, outputs: [&str; 4]) -> Side {
    Side {
        version: version.to_owned(),
        screens: Ok(outputs.into_iter().map(screen).collect()),
    }
}

/// Returns a side whose build failed with `cargo`'s output.
fn failed(version: &str, cargo: &str) -> Side {
    Side {
        version: version.to_owned(),
        screens: Err(cargo.to_owned()),
    }
}

const SAME: [&str; 4] = ["usage\n", "a  one\nb  two\n", "s1\n", "report\n"];

#[test]
fn the_summary_names_each_changed_screen_and_shows_its_diff() {
    let trial = Trial {
        published: built("0.10.0", SAME),
        candidate: built(
            "0.10.1",
            ["usage\n", "a  one\nb  TWO\n", "s1\n", "report v2\n"],
        ),
        breaking: false,
    };
    let summary = trial.to_string();
    assert_eq!(
        trial.changed(),
        vec!["trew commands list".to_owned(), "trew report".to_owned()]
    );
    let first = summary.lines().nth(2).unwrap();
    assert!(
        first.contains("2 of 4 default screens differ: trew commands list, trew report"),
        "{summary}"
    );
    assert!(summary.contains("-b  two\n+b  TWO\n"), "{summary}");
    assert!(summary.contains("-report\n+report v2\n"), "{summary}");
    assert!(
        summary.contains("## `trew schemas list`\n\nThe same with both builds"),
        "{summary}"
    );
    assert!(trial.passes());
}

#[test]
fn a_changed_exit_code_alone_counts_as_a_changed_screen() {
    let mut candidate = built("0.10.1", SAME);
    if let Ok(screens) = &mut candidate.screens {
        screens[3].code = Some(1);
    }
    let trial = Trial {
        published: built("0.10.0", SAME),
        candidate,
        breaking: false,
    };
    assert_eq!(trial.changed(), vec!["trew report".to_owned()]);
    assert!(
        trial
            .to_string()
            .contains("exits with 0 with the published crumbkit and 1 with the candidate")
    );
}

#[test]
fn unchanged_screens_pass_and_say_so() {
    let trial = Trial {
        published: built("0.10.0", SAME),
        candidate: built("0.10.1", SAME),
        breaking: false,
    };
    assert!(trial.passes());
    assert!(trial.changed().is_empty());
    assert!(
        trial
            .to_string()
            .contains("its default screens are the same")
    );
    assert_eq!(
        trial
            .to_string()
            .matches("The same with both builds")
            .count(),
        COMMANDS.len()
    );
}

#[test]
fn a_failed_candidate_build_fails_and_says_to_fix_main_when_the_release_is_not_breaking() {
    let trial = Trial {
        published: built("0.10.0", SAME),
        candidate: failed("0.10.1", "error[E0425]: cannot find value"),
        breaking: false,
    };
    assert!(!trial.passes());
    let summary = trial.to_string();
    assert!(
        summary.contains("Fix this on main before the release merges."),
        "{summary}"
    );
    assert!(
        summary.contains("error[E0425]: cannot find value"),
        "{summary}"
    );
}

#[test]
fn a_failed_candidate_build_of_a_breaking_release_says_first_that_it_is_expected() {
    let trial = Trial {
        published: built("0.10.0", SAME),
        candidate: failed("0.11.0", "error"),
        breaking: true,
    };
    assert!(!trial.passes());
    let first = trial.to_string().lines().nth(2).unwrap().to_owned();
    assert!(first.contains("so a failed build is expected"), "{first}");
}

#[test]
fn a_failed_published_build_makes_the_trial_void_and_passes() {
    let trial = Trial {
        published: failed("0.10.0", "error"),
        candidate: built("0.10.1", SAME),
        breaking: false,
    };
    assert!(trial.passes());
    assert!(
        trial
            .to_string()
            .contains("this trial is void and the release may merge")
    );
}

#[test]
fn a_trial_whose_two_builds_fail_is_void_and_passes() {
    let trial = Trial {
        published: failed("0.10.0", "error: published"),
        candidate: failed("0.10.1", "error: candidate"),
        breaking: false,
    };
    assert!(trial.passes());
    let summary = trial.to_string();
    let first = summary.lines().nth(2).unwrap();
    assert!(
        first.contains("this trial is void and the release may merge"),
        "{summary}"
    );
    assert!(summary.contains("error: published") && summary.contains("error: candidate"));
}

#[test]
fn the_summary_shows_the_output_of_an_unchanged_screen() {
    let trial = Trial {
        published: built("0.10.0", SAME),
        candidate: built("0.10.1", SAME),
        breaking: false,
    };
    assert!(trial.to_string().contains("```text\na  one\nb  two\n```"));
}

#[test]
fn output_holding_a_code_fence_cannot_close_the_summarys_fence() {
    let trial = Trial {
        published: built("0.10.0", SAME),
        candidate: built("0.10.1", ["usage\n```\n", SAME[1], SAME[2], SAME[3]]),
        breaking: false,
    };
    assert!(trial.to_string().contains("````diff\n"));
}

#[test]
fn the_diff_marks_removed_added_and_kept_lines_in_order() {
    assert_eq!(diff("a\nb\nc\n", "a\nc\nd\n"), " a\n-b\n c\n+d\n");
    assert_eq!(diff("", "x\n"), "+x\n");
    assert_eq!(diff("x\n", ""), "-x\n");
}
