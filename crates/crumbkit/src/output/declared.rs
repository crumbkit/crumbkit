//! The record of what a tool declares about what a run prints on standard
//! output: the layout of its JSON and whether crumbkit detects terminals.

use crate::JsonLayout;

#[cfg(test)]
mod tests;

/// What a tool declares about what a run prints: the layout of JSON
/// documents and whether crumbkit detects terminals.
///
/// [`Tool::output`](crate::Tool::output) takes it. Its path is
/// `crumbkit::tool::Output`, because [`crate::Run`] is the handle of one run.
#[derive(Clone, Copy, Debug)]
pub struct Output {
    /// The layout of a whole JSON document.
    json_layout: JsonLayout,
    /// The reason the tool gives for turning terminal detection off, or
    /// `None` when crumbkit asks whether a stream is a terminal.
    without_terminal_detection: Option<&'static str>,
}

impl Output {
    /// Returns the record of JSON on one line and terminal detection on.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            json_layout: JsonLayout::OneLine,
            without_terminal_detection: None,
        }
    }

    /// Sets the layout of every whole JSON document that the tool prints.
    ///
    /// ```
    /// use crumbkit::JsonLayout;
    /// use crumbkit::Tool;
    /// use crumbkit::tool;
    ///
    /// const PRETTY: JsonLayout = JsonLayout::Pretty {
    ///     reason: "Our scripts read indented JSON.",
    /// };
    /// const TOOL: Tool = Tool::new().output(tool::Output::new().json_layout(PRETTY));
    /// assert_eq!(TOOL.get_output().get_json_layout(), PRETTY);
    /// assert_eq!(Tool::new().get_output().get_json_layout(), JsonLayout::OneLine);
    /// ```
    #[must_use]
    pub const fn json_layout(mut self, layout: JsonLayout) -> Self {
        self.json_layout = layout;
        self
    }

    /// Returns the layout that
    /// [`tool::Output::json_layout`](crate::tool::Output::json_layout) set, or
    /// [`JsonLayout::OneLine`] when the tool record sets none.
    #[must_use]
    pub const fn get_json_layout(&self) -> JsonLayout {
        self.json_layout
    }

    /// Turns terminal detection off, so crumbkit never asks whether a stream
    /// is a terminal and runs no agent detection for a question.
    ///
    /// ```
    /// use crumbkit::Tool;
    /// use crumbkit::tool;
    ///
    /// const TOOL: Tool = Tool::new()
    ///     .output(tool::Output::new().without_terminal_detection("Our CI runs in a pseudo-terminal."));
    /// assert_eq!(
    ///     TOOL.get_output().get_without_terminal_detection(),
    ///     Some("Our CI runs in a pseudo-terminal.")
    /// );
    /// ```
    #[must_use]
    pub const fn without_terminal_detection(mut self, reason: &'static str) -> Self {
        self.without_terminal_detection = Some(reason);
        self
    }

    /// Returns the reason that
    /// [`tool::Output::without_terminal_detection`](crate::tool::Output::without_terminal_detection)
    /// set, or `None` when crumbkit detects terminals for this tool.
    #[must_use]
    pub const fn get_without_terminal_detection(&self) -> Option<&'static str> {
        self.without_terminal_detection
    }

    /// Reports whether crumbkit detects terminals for this tool.
    pub(crate) const fn terminal_detection(&self) -> bool {
        self.without_terminal_detection.is_none()
    }

    /// Reports whether a stream is a terminal for this tool: false with
    /// terminal detection off, without calling `terminal`, and otherwise
    /// what `terminal` reports.
    pub(crate) fn detects(&self, terminal: impl FnOnce() -> bool) -> bool {
        self.terminal_detection() && terminal()
    }
}

impl Default for Output {
    fn default() -> Self {
        Self::new()
    }
}
