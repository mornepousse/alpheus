//! Contextual actions palette (`Ctrl+K`) inside the pad, mirroring the launcher's `Ctrl+K` UX.
//!
//! Never: panic, log, or spawn anything directly.
//! See: docs/features/notes.md

/// Maximum byte length of the palette's filter query.
const MAX_QUERY: usize = 48;

/// An action the contextual palette can execute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionMenuAction {
    TogglePin,
    ToggleSidebar,
    GlobalSearch,
    SortChecked,
    RemoveChecked,
    EvalMath,
    ToggleFold,
    FollowLink,
    CopyWholeNote,
    NewNote,
    CloseNote,
    ReopenNote,
}

/// One row of the palette list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionMenuItem {
    pub action: ActionMenuAction,
    pub label: &'static str,
    pub shortcut: &'static str,
}

/// Snapshot of the pad's current state used to show only relevant contextual actions.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ActionMenuContext {
    pub pinned: bool,
    pub sidebar_open: bool,
    pub read_only: bool,
    pub has_checklist: bool,
    pub has_checked: bool,
    pub has_math: bool,
    pub has_fold: bool,
    pub has_wiki_link: bool,
    pub has_text: bool,
}

/// Transient state while the `Ctrl+K` palette overlay is open.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ActionMenuState {
    pub query: String,
    pub selected: usize,
}

impl ActionMenuState {
    pub fn push_char(&mut self, ch: char) -> bool {
        if ch.is_control() || self.query.len().saturating_add(ch.len_utf8()) > MAX_QUERY {
            return false;
        }
        self.query.push(ch);
        self.selected = 0;
        true
    }

    pub fn pop_char(&mut self) -> bool {
        if self.query.pop().is_some() {
            self.selected = 0;
            true
        } else {
            false
        }
    }

    pub fn step(&mut self, count: usize, down: bool) {
        if count == 0 {
            self.selected = 0;
            return;
        }
        self.selected =
            if down { (self.selected + 1) % count } else { self.selected.checked_sub(1).unwrap_or_else(|| count.saturating_sub(1)) };
    }
}

/// Contextual actions relevant right now.
pub fn available_items(ctx: ActionMenuContext) -> Vec<ActionMenuItem> {
    let mut items = Vec::with_capacity(11);
    items.push(ActionMenuItem {
        action: ActionMenuAction::TogglePin,
        label: if ctx.pinned { "Unpin note" } else { "Pin note" },
        shortcut: "ctrl+shift+p",
    });
    items.push(ActionMenuItem {
        action: ActionMenuAction::ToggleSidebar,
        label: if ctx.sidebar_open { "Hide sidebar" } else { "Show sidebar" },
        shortcut: "ctrl+\\",
    });
    items.push(ActionMenuItem { action: ActionMenuAction::GlobalSearch, label: "Search all notes", shortcut: "ctrl+shift+f" });
    if !ctx.read_only && ctx.has_checklist {
        items.push(ActionMenuItem { action: ActionMenuAction::SortChecked, label: "Sort checked to bottom", shortcut: "ctrl+shift+s" });
    }
    if !ctx.read_only && ctx.has_checked {
        items.push(ActionMenuItem { action: ActionMenuAction::RemoveChecked, label: "Remove checked items", shortcut: "" });
    }
    if !ctx.read_only && ctx.has_math {
        items.push(ActionMenuItem { action: ActionMenuAction::EvalMath, label: "Evaluate math line", shortcut: "ctrl+=" });
    }
    if ctx.has_fold {
        items.push(ActionMenuItem { action: ActionMenuAction::ToggleFold, label: "Toggle section fold", shortcut: "ctrl+." });
    }
    if ctx.has_wiki_link {
        items.push(ActionMenuItem { action: ActionMenuAction::FollowLink, label: "Open linked note", shortcut: "ctrl+o" });
    }
    if ctx.has_text {
        items.push(ActionMenuItem { action: ActionMenuAction::CopyWholeNote, label: "Copy whole note", shortcut: "" });
    }
    items.push(ActionMenuItem { action: ActionMenuAction::NewNote, label: "New note", shortcut: "ctrl+n" });
    if !ctx.read_only {
        items.push(ActionMenuItem { action: ActionMenuAction::CloseNote, label: "Close note", shortcut: "ctrl+w" });
    }
    items.push(ActionMenuItem { action: ActionMenuAction::ReopenNote, label: "Reopen closed note", shortcut: "ctrl+shift+t" });
    items
}

/// Filters `available_items(ctx)` by case-insensitive substring tokens in `query`.
pub fn filtered_items(ctx: ActionMenuContext, query: &str) -> Vec<ActionMenuItem> {
    let tokens: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    available_items(ctx)
        .into_iter()
        .filter(|item| {
            if tokens.is_empty() {
                return true;
            }
            let label = item.label.to_lowercase();
            let key = item.shortcut.to_lowercase();
            tokens.iter().all(|tok| label.contains(tok.as_str()) || key.contains(tok.as_str()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn available_items_adapts_to_context_and_filters_by_query() {
        let base = ActionMenuContext {
            pinned: true,
            sidebar_open: false,
            read_only: false,
            has_checklist: true,
            has_checked: true,
            has_math: true,
            has_fold: true,
            has_wiki_link: true,
            has_text: true,
        };
        let all = available_items(base);
        assert_eq!(all.first().map(|i| i.label), Some("Unpin note"));
        assert!(all.iter().any(|i| i.action == ActionMenuAction::RemoveChecked));
        assert!(all.iter().any(|i| i.action == ActionMenuAction::EvalMath));
        let math_only = filtered_items(base, "math");
        assert_eq!(math_only.len(), 1);
        assert_eq!(math_only.first().map(|i| i.action), Some(ActionMenuAction::EvalMath));

        let ro =
            ActionMenuContext { read_only: true, has_checklist: true, has_checked: true, has_text: true, ..ActionMenuContext::default() };
        let ro_items = available_items(ro);
        assert!(
            !ro_items
                .iter()
                .any(|i| matches!(i.action, ActionMenuAction::SortChecked | ActionMenuAction::RemoveChecked | ActionMenuAction::CloseNote))
        );
    }
}
