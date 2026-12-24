//! `Origin`, how the launcher was opened.

/// How the launcher was opened: what scan deliveries and window lists it takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// Mod+Space: the apps, the windows, the sources' entries, the catalog; the Tools mode is a jump.
    Apps,
    /// `alpheus-launch --tools`: the Tools mode alone.
    Tools,
    /// A script menu, the calculator, the history, the window switcher.
    Other,
}
