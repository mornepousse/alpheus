//! `ToolsState`'s rows: what the current level lists, a row as a search candidate, its question and breadcrumb.

use crate::matching::tool_hit_row::ToolHitRow;
use crate::tools::binds;
use crate::tools::catalog::choices::Choices;
use crate::tools::catalog::item::Item;
use crate::tools::nav::ToolsState;
use crate::tools::nav::level::Level;
use crate::tools::nav::row_id::RowId;
use crate::tools::nav::tool_row::ToolRow;
use crate::tools::nav::trail::Trail;
use crate::tools::panel::Panel;
use crate::tools::panel::panel_row::PanelRow;
use alpheus_launcher_kit::sources::lines::PATH_JOIN;

impl ToolsState {
    /// The flat search's rows (every entry, then every fixed choice) and their candidates.
    pub fn flat(&self) -> (&[ToolRow], &[ToolHitRow]) {
        (&self.flat, &self.flat_hits)
    }

    fn entry_row(&self, e: usize) -> Option<ToolRow> {
        let entry = self.catalog.entries.get(e)?;
        let trail = match (&entry.choices, self.states.get(e).copied().flatten()) {
            _ if let Some(why) = &entry.blocked => Trail::Category(why.reason().into_owned()),
            (Choices::None, Some(on)) => Trail::Switch(on),
            (Choices::None, None) => Trail::None,
            _ => Trail::Chevron,
        };
        Some(ToolRow { id: RowId::Entry(e), icon: entry.icon, text: entry.name.clone(), trail })
    }

    /// The choices of `entry` as the open level lists them: the fixed ones, or the lines read.
    pub fn choice_lines(&self, entry: usize) -> &[String] {
        match self.catalog.entries.get(entry).map(|e| &e.choices) {
            Some(Choices::Fixed(list)) => list,
            Some(Choices::Command) => match &self.dynamic {
                Some((e, lines)) if *e == entry => lines,
                _ => &[],
            },
            _ => &[],
        }
    }

    /// The rows of the current level, in its order.
    pub fn rows(&self) -> Vec<ToolRow> {
        match self.level {
            Level::Binds => self.bind_rows(),
            Level::Root if self.home.is_some() => self.home.iter().flat_map(Panel::tools).filter_map(|e| self.entry_row(e)).collect(),
            Level::Root => self
                .catalog
                .root_rows()
                .into_iter()
                .filter_map(|item| match item {
                    Item::Entry(e) => self.entry_row(e),
                    Item::Category(c) => self.category_row(c),
                })
                .collect(),
            Level::Category(c) => self.catalog.category_rows(c).into_iter().filter_map(|e| self.entry_row(e)).collect(),
            Level::Choices { entry } => self
                .choice_lines(entry)
                .iter()
                .enumerate()
                .map(|(k, line)| ToolRow { id: RowId::Choice(entry, k), icon: None, text: line.clone(), trail: Trail::None })
                .collect(),
            Level::Prompt { entry } => self
                .catalog
                .entries
                .get(entry)
                .and_then(|e| {
                    e.ask_for(self.asked.as_deref()).map(|label| ToolRow {
                        id: RowId::Prompt(entry),
                        icon: e.icon,
                        text: label.to_string(),
                        trail: Trail::None,
                    })
                })
                .into_iter()
                .collect(),
        }
    }

    /// The open tab's key bindings, in the order its list draws them: `<combo>  <description>`,
    /// their group at the right.
    fn bind_rows(&self) -> Vec<ToolRow> {
        let Some(b) = self.binds.as_ref() else { return Vec::new() };
        binds::rows(b, self.bind_tab)
            .into_iter()
            .filter_map(|r| if let PanelRow::Tool(i) = r { Some(i) } else { None })
            .filter_map(|i| {
                let bind = b.binds.get(i)?;
                let group = b.groups.get(bind.group).cloned().unwrap_or_default();
                Some(ToolRow {
                    id: RowId::Bind(i),
                    icon: None,
                    text: format!("{}  {}", bind.combo, bind.description),
                    trail: Trail::Category(group),
                })
            })
            .collect()
    }

    fn category_row(&self, c: usize) -> Option<ToolRow> {
        let category = self.catalog.categories.get(c)?;
        Some(ToolRow { id: RowId::Category(c), icon: Some(category.icon), text: category.name.clone(), trail: Trail::Chevron })
    }

    /// `row` as a search candidate: its name, its category's words and its history key.
    pub fn hit_row(&self, row: &ToolRow) -> ToolHitRow {
        let key = match row.id {
            RowId::Entry(e) => self.catalog.entries.get(e).map(|e| e.key.clone()),
            RowId::Choice(e, k) => match self.catalog.entries.get(e).map(|e| &e.choices) {
                // A dynamic choice is never recorded: nothing to rank it by.
                Some(Choices::Fixed(list)) => list.get(k).map(|c| self.catalog.choice_key(e, c)),
                _ => None,
            },
            // A binding is searched by its description, then by its combo and command; never recorded.
            RowId::Bind(i) => {
                let bind = self.binds.as_ref().and_then(|b| b.binds.get(i));
                return ToolHitRow {
                    name: bind.map(|b| b.description.clone()).unwrap_or_default(),
                    path_text: bind.map(|b| format!("{} {}", b.combo, b.command)).unwrap_or_default(),
                    key: String::new(),
                    parent: None,
                    category: None,
                };
            }
            RowId::Category(_) | RowId::Prompt(_) => None,
        };
        ToolHitRow { name: row.text.clone(), path_text: String::new(), key: key.unwrap_or_default(), parent: None, category: None }
    }

    /// The question a pending `row` shows: `<name>? ⏎` (the icon is the row's own), a choice of a
    /// level `<entry> · <choice>? ⏎` (a flat row's text already names its entry).
    pub fn question_text(&self, row: &ToolRow) -> String {
        match (row.id, &row.trail) {
            (RowId::Choice(e, _), Trail::None) => {
                format!("{} · {}? ⏎", self.catalog.entries.get(e).map_or("", |e| e.name.as_str()), row.text)
            }
            _ => format!("{}? ⏎", row.text),
        }
    }

    /// `Tools`, `Tools › <category>`, `Tools › <category> › <entry>`.
    pub fn breadcrumb(&self) -> String {
        let mut parts = vec!["Tools".to_string()];
        let entry = match self.level {
            Level::Root => None,
            Level::Category(c) => {
                parts.extend(self.catalog.categories.get(c).map(|c| c.name.clone()));
                None
            }
            Level::Choices { entry } | Level::Prompt { entry } => Some(entry),
            Level::Binds => {
                parts.push("Keybindings".to_string());
                None
            }
        };
        if let Some(e) = entry.and_then(|e| self.catalog.entries.get(e)) {
            parts.extend(e.category.and_then(|c| self.catalog.categories.get(c)).map(|c| c.name.clone()));
            parts.push(e.name.clone());
            // A prompt after a choice names it: `Tools › Net › Scan › Quick`.
            parts.extend(self.asked.clone().filter(|_| matches!(self.level, Level::Prompt { .. })));
        }
        parts.join(PATH_JOIN)
    }
}
