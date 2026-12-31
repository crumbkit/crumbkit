//! The test that keeps the tutorial's pages, `docs/tutorial.md` and the
//! step pages in `docs/tutorial/`, in step with the code of this package, so
//! every block of Rust that the pages show compiles.
//!
//! Each Rust block on a page belongs to the file that the nearest link
//! before it names under `examples/tutorial/`, and the test requires that
//! file to hold the block word for word.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// The directory of the tutorial's first page.
const DOCS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs");

/// The part of a link from a page to a file of this package that follows
/// the `../` steps up to the repository's root.
const LINK: &str = "examples/tutorial/";

/// One block of Rust on a page and the file that the link before it names,
/// relative to the page's directory.
struct Block {
    /// The file that must hold the block, such as
    /// `../examples/tutorial/src/bin/step_1.rs`.
    file: String,
    /// The block's lines, each ending with a line break.
    code: String,
    /// The page's line number of the block's opening fence.
    line: usize,
}

/// Returns the Rust blocks of `page`, each with the file that the last link
/// to this package before it names.
///
/// RUST-10: this reads only what the page uses: a fence of three backticks
/// followed by `rust`, and a link that sits on one line. A Markdown parser
/// such as pulldown-cmark replaces it if the page needs nested or indented
/// fences.
fn blocks(page: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut file = String::new();
    let mut open: Option<Block> = None;
    for (index, text) in page.lines().enumerate() {
        if let Some(block) = open.as_mut() {
            if text == "```" {
                blocks.extend(open.take());
            } else {
                block.code.push_str(text);
                block.code.push('\n');
            }
            continue;
        }
        if text == "```rust" {
            open = Some(Block {
                file: file.clone(),
                code: String::new(),
                line: index + 1,
            });
            continue;
        }
        if let Some(target) = link_to_package(text) {
            target.clone_into(&mut file);
        }
    }
    blocks
}

/// Returns the target of the last link on `text` that leads to a file of
/// this package, such as `../examples/tutorial/src/bin/step_1.rs`.
fn link_to_package(text: &str) -> Option<&str> {
    text.match_indices("](")
        .filter_map(|(start, _)| {
            let target = &text[start + 2..];
            let target = &target[..target.find(')')?];
            target
                .trim_start_matches("../")
                .starts_with(LINK)
                .then_some(target)
        })
        .last()
}

/// Returns the tutorial's step pages, the Markdown files in
/// `docs/tutorial/`, in name order.
fn step_pages() -> io::Result<Vec<PathBuf>> {
    let mut pages = Vec::new();
    for entry in fs::read_dir(Path::new(DOCS).join("tutorial"))? {
        let path = entry?.path();
        if path.extension().is_some_and(|extension| extension == "md") {
            pages.push(path);
        }
    }
    pages.sort();
    Ok(pages)
}

/// Returns a line for each Rust block of `page`, the text of the page at
/// `path`, that the file linked before it does not hold word for word.
fn problems(path: &Path, page: &str) -> Vec<String> {
    let directory = path.parent().unwrap_or(path);
    let name = path.display();
    let mut problems = Vec::new();
    for block in &blocks(page) {
        if block.file.is_empty() {
            problems.push(format!(
                "{name} line {}: no link to a file of examples/tutorial comes before the block",
                block.line
            ));
            continue;
        }
        match fs::read_to_string(directory.join(&block.file)) {
            Ok(source) if source.contains(&block.code) => {}
            Ok(_) => problems.push(format!(
                "{name} line {}: {} does not hold the block word for word",
                block.line, block.file
            )),
            Err(error) => problems.push(format!(
                "{name} line {}: {} cannot be read: {error}",
                block.line, block.file
            )),
        }
    }
    problems
}

#[test]
fn every_rust_block_on_the_page_is_part_of_the_file_linked_before_it() {
    let first = Path::new(DOCS).join("tutorial.md");
    let pages: Vec<PathBuf> = [first].into_iter().chain(step_pages().unwrap()).collect();
    let mut found = Vec::new();
    for path in &pages {
        let page = fs::read_to_string(path).unwrap();
        found.extend(problems(path, &page));
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
fn each_of_the_four_steps_has_a_page_that_shows_its_rust() {
    let pages = step_pages().unwrap();
    assert_eq!(pages.len(), 4, "docs/tutorial/ holds {} pages", pages.len());
    for page in &pages {
        let text = fs::read_to_string(page).unwrap();
        assert!(
            !blocks(&text).is_empty(),
            "{} shows no Rust block",
            page.display()
        );
    }
}
