//! `CenterThen`, what `center` asks for after the tab.

/// What `center` asks for after the tab: a preset of the Diagnostics tab or a tool to run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CenterThen {
    Preset(String),
    Tool(String),
}
