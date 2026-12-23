//! The process start check (KIT-9), which reads a package's own source and
//! fails a child process that has no time limit and no reason why.

use std::fs;
use std::path::{Path, PathBuf};

use syn::ext::IdentExt as _;
use syn::spanned::Spanned as _;
use syn::visit::{self, Visit};
use syn::{
    Attribute, Expr, ExprCall, ExprMethodCall, ImplItem, Item, ItemMod, Lit, Local, Meta, Stmt,
    TraitItem,
};

use crate::tree;

#[cfg(test)]
mod tests;

/// The two marks that a reason, or a comment, starts with.
const MARKS: [&str; 2] = ["no limit:", "own limit:"];

/// The mark that the comment above a `RunOptions` with no deadline starts
/// with.
const COMMENT_MARK: &str = "// no limit:";

/// The methods of `std::process::Command` that start a child.
const STARTS: [&str; 3] = ["spawn", "status", "output"];

/// The most module files that one attribute's walk follows into, one inside
/// another, which stops a walk whose modules name each other.
const MAX_MODULE_DEPTH: usize = 32;

/// Checks the Rust files under the package's `src/` folder against KIT-9.
///
/// A program starts a child through `crumbkit_process::run` or
/// `crumbkit_child::hand_over`. Any other start carries an `#[expect]` or
/// `#[allow]` of `clippy::disallowed_methods` or `clippy::disallowed_types`
/// whose reason starts with `no limit: <why>`, for a child that must outlive
/// any deadline, or `own limit: <how>`, for code that sets its own deadline
/// and output limit. The check reads each such attribute, a file's inner
/// attributes included, that covers a call of `spawn`, `status` or `output`
/// with no arguments, or that lists `disallowed_types` and covers the name
/// `Child`. An attribute on an outline `mod name;`, or an inner attribute of
/// a crate root such as `lib.rs` or `main.rs`, also covers the files that
/// those modules bring in, as it does for clippy. A module whose file the
/// check cannot find or parse, or that names its file with `#[path]`, counts
/// as a start, so its attribute needs a mark.
///
/// A function or method that builds `RunOptions::new()` or
/// `RunOptions::default()` also calls `.deadline(` in its body, closures
/// included. Otherwise the comment directly above the statement that builds
/// the options starts with `// no limit: <why>`.
///
/// Test code is skipped: files named `tests.rs`, folders named `tests`, and
/// items marked `#[cfg(test)]` or `#[test]`. The check reads names, not
/// types, so it cannot see options passed between functions, a deadline set
/// on one branch only, a deadline far in the future, another type's
/// `deadline` method, or options built by a macro or under another name.
///
/// [`conventions!`](crate::conventions) runs it on the folder where cargo
/// runs the test, which is the package's root.
///
/// ```no_run
/// crumbkit_test::check_process_starts(env!("CARGO_MANIFEST_DIR"));
/// ```
///
/// # Panics
///
/// Panics when a file cannot be read or parsed, or names each place that
/// breaks the rule by file and line. The message's first line is
/// `the command tree breaks crumbkit's process start rules:`.
pub fn check_process_starts(package: impl AsRef<Path>) {
    tree::report(
        "process start rules",
        &package_problems(&package.as_ref().join("src")),
    );
}

/// Returns the problems of the Rust files under the package's `src` folder.
fn package_problems(src: &Path) -> Vec<String> {
    let mut problems = Vec::new();
    let mut files = Vec::new();
    collect(src, &mut files, &mut problems);
    files.sort();
    for file in files {
        match fs::read_to_string(&file) {
            Ok(source) => problems.extend(check_source(&file.display().to_string(), &source)),
            Err(error) => problems.push(format!("{}: cannot be read: {error}", file.display())),
        }
    }
    problems
}

/// Adds each Rust file under `dir` that is not test code to `files`.
fn collect(dir: &Path, files: &mut Vec<PathBuf>, problems: &mut Vec<String>) {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) => {
            problems.push(format!("{}: cannot be read: {error}", dir.display()));
            return;
        }
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        if path.is_dir() {
            if name != "tests" {
                collect(&path, files, problems);
            }
        } else if path.extension().is_some_and(|extension| extension == "rs") && name != "tests.rs"
        {
            files.push(path);
        }
    }
}

/// Returns the problems of the Rust source `source`, which `file` names.
fn check_source(file: &str, source: &str) -> Vec<String> {
    let parsed = match syn::parse_file(source) {
        Ok(parsed) => parsed,
        Err(error) => return vec![format!("{file}: cannot be parsed: {error}")],
    };
    let mut checker = Checker {
        file,
        lines: source.lines().collect(),
        dir: module_dir(Path::new(file)),
        problems: Vec::new(),
    };
    checker.attributes(&parsed.attrs, |finder| visit::visit_file(finder, &parsed));
    checker.visit_file(&parsed);
    checker.problems
}

/// Walks one file and records each place that breaks KIT-9.
struct Checker<'a> {
    /// The file's name in a problem.
    file: &'a str,
    /// The file's lines, which hold the comments that syn drops.
    lines: Vec<&'a str>,
    /// The folder that holds the files of the outline modules declared
    /// where the walk is.
    dir: PathBuf,
    /// What the walk found.
    problems: Vec<String>,
}

impl Checker<'_> {
    /// Records a problem for each attribute of `attrs` that excuses a child
    /// start in the code that `walk` visits, and whose reason has no mark.
    fn attributes(&mut self, attrs: &[Attribute], walk: impl Fn(&mut Finder)) {
        for attr in attrs {
            let Some(excuse) = Excuse::read(attr) else {
                continue;
            };
            let mut finder = Finder::new(self.dir.clone(), 0);
            walk(&mut finder);
            let starts = (excuse.methods && finder.start) || (excuse.types && finder.child);
            if starts && !marked(excuse.reason.as_deref()) {
                self.problems.push(format!(
                    "{}:{}: a child process starts outside crumbkit_process::run, and the reason \
                     of this attribute does not say why it needs no limit. Run it through \
                     crumbkit_process::run with a deadline, or start the reason with \
                     `no limit: <why>` for a child that must outlive any deadline, such as a \
                     long-lived service, or `own limit: <how>` when the code sets its own \
                     deadline and output limit",
                    self.file,
                    attr.span().start().line
                ));
            }
        }
    }

    /// Records a problem for each `RunOptions` that the body `walk` builds
    /// when the body sets no deadline and no comment says why.
    fn body(&mut self, walk: impl FnOnce(&mut Body)) {
        let mut body = Body::default();
        walk(&mut body);
        if body.deadline {
            return;
        }
        for line in body.builds {
            if !self.commented(line) {
                self.problems.push(format!(
                    "{}:{line}: this function builds RunOptions and sets no deadline, so the \
                     run can wait for ever. Call .deadline(..) on the options, or put a comment \
                     that starts with `{COMMENT_MARK} <why>` directly above this statement for a \
                     run that must outlive any deadline, such as one a person stops",
                    self.file
                ));
            }
        }
    }

    /// Returns true when the comment directly above the line `line`, counted
    /// from 1, starts with the no-limit mark.
    fn commented(&self, line: usize) -> bool {
        let above = self.lines[..line.saturating_sub(1).min(self.lines.len())]
            .iter()
            .rev()
            .map(|text| text.trim_start())
            .take_while(|text| text.starts_with("//"))
            .last();
        above.is_some_and(|text| {
            text.strip_prefix(COMMENT_MARK)
                .is_some_and(|why| !why.trim().is_empty())
        })
    }
}

impl<'ast> Visit<'ast> for Checker<'_> {
    fn visit_item(&mut self, item: &'ast Item) {
        let attrs = item_attrs(item);
        if is_test(attrs) {
            return;
        }
        self.attributes(attrs, |finder| visit::visit_item(finder, item));
        if let Item::Fn(function) = item {
            self.body(|body| body.visit_block(&function.block));
        }
        if let Item::Mod(module) = item
            && module.content.is_some()
        {
            self.dir.push(module.ident.unraw().to_string());
            visit::visit_item(self, item);
            self.dir.pop();
        } else {
            visit::visit_item(self, item);
        }
    }

    fn visit_impl_item(&mut self, item: &'ast ImplItem) {
        let attrs = match item {
            ImplItem::Const(item) => &item.attrs,
            ImplItem::Fn(item) => &item.attrs,
            ImplItem::Type(item) => &item.attrs,
            ImplItem::Macro(item) => &item.attrs,
            _ => &[][..],
        };
        if is_test(attrs) {
            return;
        }
        self.attributes(attrs, |finder| visit::visit_impl_item(finder, item));
        if let ImplItem::Fn(function) = item {
            self.body(|body| body.visit_block(&function.block));
        }
        visit::visit_impl_item(self, item);
    }

    fn visit_trait_item(&mut self, item: &'ast TraitItem) {
        let attrs = match item {
            TraitItem::Const(item) => &item.attrs,
            TraitItem::Fn(item) => &item.attrs,
            TraitItem::Type(item) => &item.attrs,
            TraitItem::Macro(item) => &item.attrs,
            _ => &[][..],
        };
        if is_test(attrs) {
            return;
        }
        self.attributes(attrs, |finder| visit::visit_trait_item(finder, item));
        if let TraitItem::Fn(function) = item
            && let Some(block) = &function.default
        {
            self.body(|body| body.visit_block(block));
        }
        visit::visit_trait_item(self, item);
    }

    fn visit_local(&mut self, local: &'ast Local) {
        self.attributes(&local.attrs, |finder| visit::visit_local(finder, local));
        visit::visit_local(self, local);
    }

    fn visit_expr(&mut self, expr: &'ast Expr) {
        self.attributes(expr_attrs(expr), |finder| visit::visit_expr(finder, expr));
        visit::visit_expr(self, expr);
    }
}

/// What an `#[expect]` or `#[allow]` of clippy's disallowed lints excuses.
struct Excuse {
    /// Whether it lists `clippy::disallowed_methods`.
    methods: bool,
    /// Whether it lists `clippy::disallowed_types`.
    types: bool,
    /// Its `reason`, when it has one.
    reason: Option<String>,
}

impl Excuse {
    /// Reads `attr`, or returns `None` when it excuses neither lint.
    fn read(attr: &Attribute) -> Option<Self> {
        if !(attr.path().is_ident("expect") || attr.path().is_ident("allow")) {
            return None;
        }
        let metas = attr
            .parse_args_with(syn::punctuated::Punctuated::<Meta, syn::Token![,]>::parse_terminated)
            .ok()?;
        let mut excuse = Self {
            methods: false,
            types: false,
            reason: None,
        };
        for meta in metas {
            match meta {
                Meta::Path(path) => {
                    let names: Vec<String> = path
                        .segments
                        .iter()
                        .map(|segment| segment.ident.to_string())
                        .collect();
                    match names.as_slice() {
                        [clippy, lint] if clippy == "clippy" && lint == "disallowed_methods" => {
                            excuse.methods = true;
                        }
                        [clippy, lint] if clippy == "clippy" && lint == "disallowed_types" => {
                            excuse.types = true;
                        }
                        _ => {}
                    }
                }
                Meta::NameValue(pair) if pair.path.is_ident("reason") => {
                    if let Expr::Lit(literal) = &pair.value
                        && let Lit::Str(text) = &literal.lit
                    {
                        excuse.reason = Some(text.value());
                    }
                }
                _ => {}
            }
        }
        (excuse.methods || excuse.types).then_some(excuse)
    }
}

/// Returns true when `reason` starts with a mark and says something after
/// it.
fn marked(reason: Option<&str>) -> bool {
    reason.is_some_and(|reason| {
        MARKS.iter().any(|mark| {
            reason
                .trim_start()
                .strip_prefix(mark)
                .is_some_and(|why| !why.trim().is_empty())
        })
    })
}

/// Finds a child start in the code that an attribute covers, the files of
/// its outline modules included.
struct Finder {
    /// Whether a call of `spawn`, `status` or `output` with no arguments
    /// appears.
    start: bool,
    /// Whether the name `Child` appears.
    child: bool,
    /// The folder that holds the files of the outline modules declared
    /// where the walk is.
    dir: PathBuf,
    /// How many module files the walk is inside.
    depth: usize,
}

impl Finder {
    /// Returns a finder that has found nothing, which reads outline modules
    /// from `dir`.
    fn new(dir: PathBuf, depth: usize) -> Self {
        Self {
            start: false,
            child: false,
            dir,
            depth,
        }
    }

    /// Walks the file of the outline module `module`, as rustc finds it.
    ///
    /// This follows only the default layout, `name.rs` or `name/mod.rs`
    /// beside the declaring module. It does not resolve `#[path]`, whose
    /// base depends on whether an inline module surrounds it, so a module
    /// with `#[path]`, a file that is missing or does not parse, and a walk
    /// past `MAX_MODULE_DEPTH` count as a start and a `Child`, and the
    /// attribute that covers them needs a mark. Resolving `#[path]` would
    /// need the declaring file's own folder beside `dir`.
    fn outline(&mut self, module: &ItemMod) {
        let name = module.ident.unraw().to_string();
        let has_path = module.attrs.iter().any(|attr| attr.path().is_ident("path"));
        let parsed = (!has_path && self.depth < MAX_MODULE_DEPTH)
            .then(|| {
                [
                    self.dir.join(format!("{name}.rs")),
                    self.dir.join(&name).join("mod.rs"),
                ]
                .iter()
                .find_map(|file| fs::read_to_string(file).ok())
            })
            .flatten()
            .and_then(|source| syn::parse_file(&source).ok());
        let Some(parsed) = parsed else {
            self.start = true;
            self.child = true;
            return;
        };
        let mut inner = Self::new(self.dir.join(&name), self.depth + 1);
        visit::visit_file(&mut inner, &parsed);
        self.start |= inner.start;
        self.child |= inner.child;
    }
}

impl<'ast> Visit<'ast> for Finder {
    /// Skips a test module, and reads an outline module's file.
    fn visit_item_mod(&mut self, module: &'ast ItemMod) {
        if is_test(&module.attrs) {
            return;
        }
        if module.content.is_some() {
            self.dir.push(module.ident.unraw().to_string());
            visit::visit_item_mod(self, module);
            self.dir.pop();
        } else {
            self.outline(module);
        }
    }

    fn visit_expr_method_call(&mut self, call: &'ast ExprMethodCall) {
        if call.args.is_empty() && STARTS.iter().any(|start| call.method == start) {
            self.start = true;
        }
        visit::visit_expr_method_call(self, call);
    }

    fn visit_ident(&mut self, ident: &'ast proc_macro2::Ident) {
        if ident == "Child" {
            self.child = true;
        }
    }
}

/// Reads one function body for `RunOptions` and `deadline`.
#[derive(Default)]
struct Body {
    /// The first line of each statement that builds `RunOptions`.
    builds: Vec<usize>,
    /// Whether the body calls a method named `deadline`.
    deadline: bool,
    /// The first line of each statement that the walk is inside.
    statements: Vec<usize>,
}

impl<'ast> Visit<'ast> for Body {
    fn visit_stmt(&mut self, stmt: &'ast Stmt) {
        self.statements.push(stmt.span().start().line);
        visit::visit_stmt(self, stmt);
        self.statements.pop();
    }

    fn visit_expr_call(&mut self, call: &'ast ExprCall) {
        if let Expr::Path(path) = &*call.func {
            let names: Vec<String> = path
                .path
                .segments
                .iter()
                .map(|segment| segment.ident.to_string())
                .collect();
            if let [.., options, build] = names.as_slice()
                && options == "RunOptions"
                && (build == "new" || build == "default")
            {
                let line = self
                    .statements
                    .last()
                    .copied()
                    .unwrap_or_else(|| call.span().start().line);
                self.builds.push(line);
            }
        }
        visit::visit_expr_call(self, call);
    }

    fn visit_expr_method_call(&mut self, call: &'ast ExprMethodCall) {
        if call.method == "deadline" {
            self.deadline = true;
        }
        visit::visit_expr_method_call(self, call);
    }

    /// A function inside the body is a body of its own, which the checker
    /// reads apart.
    fn visit_item(&mut self, _item: &'ast Item) {}
}

/// Returns the folder that holds the files of the outline modules that the
/// file `file` declares at its top level.
///
/// A crate root, such as `src/lib.rs`, `src/main.rs` or a file directly in
/// `src/bin/`, and a `mod.rs` keep them beside themselves; any other file
/// `name.rs` keeps them in the folder `name`.
fn module_dir(file: &Path) -> PathBuf {
    let parent = file.parent().unwrap_or_else(|| Path::new(""));
    let name = file.file_name().and_then(|name| name.to_str());
    let in_bin = parent.file_name().is_some_and(|folder| folder == "bin")
        && parent
            .parent()
            .and_then(Path::file_name)
            .is_some_and(|folder| folder == "src");
    let root = in_bin || matches!(name, Some("lib.rs" | "main.rs" | "mod.rs"));
    match file.file_stem() {
        Some(stem) if !root => parent.join(stem),
        _ => parent.to_path_buf(),
    }
}

/// Returns true when `attrs` mark test code.
fn is_test(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|attr| {
        attr.path().is_ident("test")
            || (attr.path().is_ident("cfg")
                && attr
                    .parse_args::<syn::Path>()
                    .is_ok_and(|path| path.is_ident("test")))
    })
}

/// Returns the attributes of `item`.
fn item_attrs(item: &Item) -> &[Attribute] {
    match item {
        Item::Const(item) => &item.attrs,
        Item::Enum(item) => &item.attrs,
        Item::ExternCrate(item) => &item.attrs,
        Item::Fn(item) => &item.attrs,
        Item::ForeignMod(item) => &item.attrs,
        Item::Impl(item) => &item.attrs,
        Item::Macro(item) => &item.attrs,
        Item::Mod(item) => &item.attrs,
        Item::Static(item) => &item.attrs,
        Item::Struct(item) => &item.attrs,
        Item::Trait(item) => &item.attrs,
        Item::TraitAlias(item) => &item.attrs,
        Item::Type(item) => &item.attrs,
        Item::Union(item) => &item.attrs,
        Item::Use(item) => &item.attrs,
        _ => &[],
    }
}

/// Returns the attributes of `expr`.
fn expr_attrs(expr: &Expr) -> &[Attribute] {
    match expr {
        Expr::Array(expr) => &expr.attrs,
        Expr::Assign(expr) => &expr.attrs,
        Expr::Async(expr) => &expr.attrs,
        Expr::Await(expr) => &expr.attrs,
        Expr::Binary(expr) => &expr.attrs,
        Expr::Block(expr) => &expr.attrs,
        Expr::Call(expr) => &expr.attrs,
        Expr::Cast(expr) => &expr.attrs,
        Expr::Closure(expr) => &expr.attrs,
        Expr::Field(expr) => &expr.attrs,
        Expr::ForLoop(expr) => &expr.attrs,
        Expr::If(expr) => &expr.attrs,
        Expr::Loop(expr) => &expr.attrs,
        Expr::Match(expr) => &expr.attrs,
        Expr::MethodCall(expr) => &expr.attrs,
        Expr::Paren(expr) => &expr.attrs,
        Expr::Path(expr) => &expr.attrs,
        Expr::Reference(expr) => &expr.attrs,
        Expr::Return(expr) => &expr.attrs,
        Expr::Struct(expr) => &expr.attrs,
        Expr::Try(expr) => &expr.attrs,
        Expr::Tuple(expr) => &expr.attrs,
        Expr::Unary(expr) => &expr.attrs,
        Expr::Unsafe(expr) => &expr.attrs,
        Expr::While(expr) => &expr.attrs,
        _ => &[],
    }
}
