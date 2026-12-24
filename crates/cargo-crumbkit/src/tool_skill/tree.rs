//! A tool's command tree, read from its `commands list --all --json --full`
//! document, which `tool-skill check` checks command lines against.

pub(crate) use crumbkit_markdown::commands::{Argument, Command, CommandPath};
use crumbkit_markdown::commands::{CommandsList, ReadError};

#[cfg(test)]
pub(crate) mod tests;

/// Every visible command of a tool with its arguments.
#[derive(Debug)]
pub(crate) struct Tree {
    /// The commands, read once through crumbkit-markdown's reader of the
    /// `<tool>/commands-list/v1` document.
    list: CommandsList,
    /// The root command's path as help writes it, such as `shelf`.
    name: String,
}

impl Tree {
    /// Returns the tree that `stdout`, the output of `commands list --all
    /// --json --full`, lists.
    ///
    /// # Errors
    ///
    /// Returns the [`ReadError`] that names why `stdout` is not a whole
    /// `<tool>/commands-list/v1` document of at least one command.
    pub(crate) fn read(stdout: &[u8]) -> Result<Self, ReadError> {
        let list = CommandsList::read(stdout)?;
        let name = list.root().path.to_string();
        Ok(Self { list, name })
    }

    /// Returns the root command.
    pub(crate) fn root(&self) -> &Command {
        self.list.root()
    }

    /// Returns the name that the root command runs as, such as `shelf`.
    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    /// Returns the path of `below`, a command's words below the root joined
    /// by spaces as a usage log writes them, such as `books show` for
    /// `shelf books show`, or `None` when `below` holds an empty word.
    pub(crate) fn below_root(&self, below: &str) -> Option<CommandPath> {
        CommandPath::from_words(
            self.root()
                .path
                .words()
                .iter()
                .map(String::as_str)
                .chain(below.split(' ')),
        )
    }

    /// Returns the command at `path`, such as `shelf books list`.
    pub(crate) fn command(&self, path: &CommandPath) -> Option<&Command> {
        self.commands().find(|command| command.path == *path)
    }

    /// Returns every command, the root first and then the commands below it
    /// in depth-first order.
    pub(crate) fn commands(&self) -> impl Iterator<Item = &Command> {
        self.list.commands().iter()
    }

    /// Returns the flag called `name`, by its long or short name, that the
    /// command at `path` accepts: one of its own, or a global flag of a
    /// command above it. It returns `None` when `path` names no command or
    /// the command accepts no such flag.
    pub(crate) fn flag(&self, path: &CommandPath, name: &str) -> Option<&Argument> {
        let own = self.command(path)?;
        own.arguments
            .iter()
            .find(|argument| argument.is_called(name))
            .or_else(|| {
                self.commands()
                    .filter(|command| path.is_below(&command.path))
                    .flat_map(|command| &command.arguments)
                    .find(|argument| argument.global && argument.is_called(name))
            })
    }

    /// Reports whether the command at `path` has a visible subcommand.
    pub(crate) fn has_subcommands(&self, path: &CommandPath) -> bool {
        self.subcommands(path).next().is_some()
    }

    /// Returns the names of the visible subcommands one word below the
    /// command at `path`, such as `list` for `shelf books`.
    fn subcommands<'a>(&'a self, path: &'a CommandPath) -> impl Iterator<Item = &'a str> {
        self.commands()
            .filter(move |command| command.path.is_child_of(path))
            .map(|command| command.path.name())
    }

    /// Reports whether the command at `path` is a dispatcher: a command,
    /// such as `shelf call`, with a subcommand whose name holds a dot, such
    /// as `books.add`. A dispatcher runs commands named `<group>.<name>`,
    /// whose group is often a plugin.
    pub(crate) fn is_dispatcher(&self, path: &CommandPath) -> bool {
        self.subcommands(path).any(|name| name.contains('.'))
    }

    /// Reports whether the dispatcher at `path` lists a subcommand in
    /// `group`, whose name starts with the group and a dot, such as
    /// `books.add` in the group `books`.
    pub(crate) fn has_group(&self, path: &CommandPath, group: &str) -> bool {
        self.subcommands(path).any(|name| {
            name.strip_prefix(group)
                .is_some_and(|rest| rest.starts_with('.'))
        })
    }
}
