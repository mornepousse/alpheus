//! Pure state and filtering for the collapsible notebook sidebar: smart filters (`All`, pinned,
//! open tasks, `#tag`), global full-text + `#tag` search, and pinned-first ordering.
//!
//! Never: panic, log, touch the disk, or name `Tabs`.
//! See: docs/features/notes.md

use crate::tabs::tab::Tab;
use crate::text::summary::tag_matches;

/// Maximum `#tag` pills shown alongside the built-in smart filters.
const MAX_TAG_PILLS: usize = 6;
/// Maximum byte length of the sidebar global search query.
pub const MAX_QUERY: usize = 64;

/// Built-in smart filters in the sidebar header.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum SmartFilter {
    #[default]
    All,
    Pinned,
    OpenTasks,
    Tag(String),
}

impl SmartFilter {
    /// Compact pill label shown in the sidebar filter bar.
    pub fn label(&self) -> String {
        match self {
            SmartFilter::All => "All".to_string(),
            SmartFilter::Pinned => "★".to_string(),
            SmartFilter::OpenTasks => "☑".to_string(),
            SmartFilter::Tag(t) => format!("#{t}"),
        }
    }
}

/// View-only state for the collapsible sidebar. Dropped when the pad closes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SidebarState {
    pub open: bool,
    pub focused: bool,
    pub query: String,
    pub filter: SmartFilter,
    pub selected: usize,
}

impl SidebarState {
    /// Closes the sidebar and clears transient filter/search state.
    pub fn close(&mut self) {
        self.open = false;
        self.focused = false;
        self.query.clear();
        self.filter = SmartFilter::All;
        self.selected = 0;
    }

    /// Clamps `selected` to the current filtered count.
    pub fn clamp_selection(&mut self, count: usize) {
        if count == 0 {
            self.selected = 0;
        } else if self.selected >= count {
            self.selected = count.saturating_sub(1);
        }
    }

    /// Moves the highlighted note up or down with wrap-around.
    pub fn step(&mut self, count: usize, down: bool) {
        if count == 0 {
            self.selected = 0;
            return;
        }
        self.selected =
            if down { (self.selected + 1) % count } else { self.selected.checked_sub(1).unwrap_or_else(|| count.saturating_sub(1)) };
    }

    /// Cycles the active smart filter pill forward or backward across `filter_pills(tabs)`.
    pub fn cycle_filter(&mut self, tabs: &[Tab], forward: bool) {
        let pills = filter_pills(tabs);
        if pills.is_empty() {
            self.filter = SmartFilter::All;
            return;
        }
        let pos = pills.iter().position(|p| p == &self.filter).unwrap_or(0);
        let next = if forward { (pos + 1) % pills.len() } else { pos.checked_sub(1).unwrap_or_else(|| pills.len().saturating_sub(1)) };
        if let Some(pill) = pills.get(next) {
            self.filter = pill.clone();
            self.selected = 0;
        }
    }

    /// Appends a character to the search query (respecting `MAX_QUERY`).
    pub fn push_char(&mut self, ch: char) -> bool {
        if ch.is_control() || self.query.len().saturating_add(ch.len_utf8()) > MAX_QUERY {
            return false;
        }
        self.query.push(ch);
        self.selected = 0;
        true
    }

    /// Pops the last scalar from the search query.
    pub fn pop_char(&mut self) -> bool {
        if self.query.pop().is_some() {
            self.selected = 0;
            true
        } else {
            false
        }
    }
}

/// Top `#tags` across `tabs` sorted by frequency descending, then alphabetically.
pub fn top_tags(tabs: &[Tab]) -> Vec<(String, usize)> {
    let mut counts: Vec<(String, usize)> = Vec::new();
    for tab in tabs {
        for tag in &tab.tags {
            if let Some((_, count)) = counts.iter_mut().find(|(name, _)| name == tag) {
                *count += 1;
            } else {
                counts.push((tag.clone(), 1));
            }
        }
    }
    counts.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    counts.into_iter().take(MAX_TAG_PILLS).collect()
}

/// Available smart filter pills for the current tabs: `All`, then `Pinned` (if any), `OpenTasks`
/// (if any), and the top `#tags`.
pub fn filter_pills(tabs: &[Tab]) -> Vec<SmartFilter> {
    let mut pills = vec![SmartFilter::All];
    if tabs.iter().any(|t| t.pinned) {
        pills.push(SmartFilter::Pinned);
    }
    if tabs.iter().any(|t| t.open_tasks > 0) {
        pills.push(SmartFilter::OpenTasks);
    }
    for (tag, _) in top_tags(tabs) {
        pills.push(SmartFilter::Tag(tag));
    }
    pills
}

/// Indices into `tabs` matching `filter` and `query`, ordered with pinned notes first and
/// preserving relative tab order within each group.
pub fn filtered_indices(tabs: &[Tab], filter: &SmartFilter, query: &str) -> Vec<usize> {
    let tokens: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    let mut pinned: Vec<usize> = Vec::new();
    let mut rest: Vec<usize> = Vec::new();
    for (idx, tab) in tabs.iter().enumerate() {
        if !matches_filter(tab, filter) || !matches_query(tab, &tokens) {
            continue;
        }
        if tab.pinned {
            pinned.push(idx);
        } else {
            rest.push(idx);
        }
    }
    pinned.extend(rest);
    pinned
}

fn matches_filter(tab: &Tab, filter: &SmartFilter) -> bool {
    match filter {
        SmartFilter::All => true,
        SmartFilter::Pinned => tab.pinned,
        SmartFilter::OpenTasks => tab.open_tasks > 0,
        SmartFilter::Tag(tag) => tab.tags.iter().any(|t| tag_matches(t, tag)),
    }
}

fn matches_query(tab: &Tab, tokens: &[String]) -> bool {
    if tokens.is_empty() {
        return true;
    }
    let name_lower = tab.name.to_lowercase();
    let preview_lower = tab.preview.to_lowercase();
    tokens.iter().all(|tok| {
        if let Some(tag_q) = tok.strip_prefix('#').filter(|s| !s.is_empty()) {
            tab.tags.iter().any(|t| tag_matches(t, tag_q))
        } else {
            name_lower.contains(tok.as_str())
                || preview_lower.contains(tok.as_str())
                || tab.tags.iter().any(|t| t.contains(tok.as_str()))
                || tab.search_body.as_deref().is_some_and(|body| body.contains(tok.as_str()))
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tab(number: u8, name: &str, pinned: bool, body: &str) -> Tab {
        let mut t = Tab {
            number,
            name: name.to_string(),
            read_only: false,
            pinned,
            preview: String::new(),
            tags: Vec::new(),
            open_tasks: 0,
            done_tasks: 0,
            search_body: Some(body.to_lowercase()),
        };
        t.apply_meta(body);
        t
    }

    #[test]
    fn filtered_indices_puts_pinned_first_and_filters_by_smart_views_and_query() {
        let tabs = vec![
            tab(1, "groceries", false, "# Groceries\n[ ] Milk #home"),
            tab(2, "rust", true, "# Rust\nNotes on #dev/rust async"),
            tab(3, "ideas", false, "# Ideas\n[x] Done #dev"),
        ];
        assert_eq!(filtered_indices(&tabs, &SmartFilter::All, ""), vec![1, 0, 2]);
        assert_eq!(filtered_indices(&tabs, &SmartFilter::Pinned, ""), vec![1]);
        assert_eq!(filtered_indices(&tabs, &SmartFilter::OpenTasks, ""), vec![0]);
        assert_eq!(filtered_indices(&tabs, &SmartFilter::Tag("dev".to_string()), ""), vec![1, 2]);
        assert_eq!(filtered_indices(&tabs, &SmartFilter::All, "#dev async"), vec![1]);
        assert_eq!(filtered_indices(&tabs, &SmartFilter::All, "milk"), vec![0]);
    }

    #[test]
    fn cycle_filter_walks_available_pills() {
        let tabs = vec![tab(1, "a", true, "# A\n[ ] Task #dev"), tab(2, "b", false, "# B\nBody #dev")];
        let mut s = SidebarState { open: true, ..SidebarState::default() };
        s.cycle_filter(&tabs, true);
        assert_eq!(s.filter, SmartFilter::Pinned);
        s.cycle_filter(&tabs, true);
        assert_eq!(s.filter, SmartFilter::OpenTasks);
        s.cycle_filter(&tabs, true);
        assert_eq!(s.filter, SmartFilter::Tag("dev".to_string()));
        s.cycle_filter(&tabs, true);
        assert_eq!(s.filter, SmartFilter::All);
    }
}
