//! The preview pane's lines: the capped wrap and what the pane says about the selected row.

use super::*;

/// `wrap`, but kept to at most `budget` lines: the last kept line ends with "…" when more
/// would have followed. Used for the parts of the preview that can grow
/// without bound (a comment, a window title) so what comes after — the actions, the "enter"
/// hint — is never pushed off the panel and silently dropped.
pub(super) fn capped_wrap(text: &str, width: u16, budget: usize) -> Vec<String> {
    let mut lines = wrap(text, width);
    if lines.len() > budget {
        lines.truncate(budget);
        if let Some(last) = lines.last_mut()
            && !last.ends_with('…')
        {
            last.push('…');
        }
    }
    lines
}

/// The preview's lines for the selected result, each with its style — always something
/// (2026-10-05): an app shows its name, generic name, description and binary even
/// without actions; a window its full title, its app, its workspace and what Enter does; a
/// command its name and path; a script line nothing (script mode reserves no panel, so
/// `render` never calls this for it). `budget` is how many rows the panel actually has: the
/// one part that can grow without bound (a comment, a window title) is capped so the fixed
/// part after it — the actions, the "enter" hint — is never silently pushed off.
pub(super) fn preview_lines(l: &Launcher, width: u16, budget: usize) -> Vec<(String, Style)> {
    let mut out = Vec::new();
    let Some(hit) = l.selected_hit() else { return out };
    match hit.source {
        Source::App(i) => {
            let Some(e) = l.catalog.as_ref().and_then(|c| c.apps.get(i)) else { return out };
            out.push((e.name.clone(), Style::BOLD_ACCENT));
            if let Some(g) = &e.generic_name {
                out.push((g.clone(), Style::NORMAL));
            }
            let mut tail = Vec::new();
            tail.push((String::new(), Style::NORMAL));
            if let Some(p) = exec_program(&e.exec) {
                tail.push((format!("exec: {p}"), Style::MUTED));
            }
            for a in &e.actions {
                tail.push((format!("· {}", a.name), Style::NORMAL));
            }
            if let Some(c) = &e.comment {
                out.push((String::new(), Style::NORMAL));
                let comment_budget = budget.saturating_sub(out.len() + tail.len());
                out.extend(capped_wrap(c, width, comment_budget).into_iter().map(|t| (t, Style::NORMAL)));
            }
            out.extend(tail);
        }
        Source::Window(i) => {
            let w = &l.windows[i];
            let app_name = l
                .catalog
                .as_ref()
                .and_then(|c| app_for_window(&c.apps, &w.class))
                .and_then(|a| l.catalog.as_ref().map(|c| c.apps[a].name.clone()));
            let tail = [
                (app_name.unwrap_or_else(|| w.class.clone()), Style::MUTED),
                (format!("window · workspace {}", w.workspace), Style::MUTED),
                (String::new(), Style::NORMAL),
                ("enter  focus".to_string(), Style::NORMAL),
            ];
            let title_budget = budget.saturating_sub(tail.len());
            out.extend(capped_wrap(window_title(w), width, title_budget).into_iter().map(|t| (t, Style::BOLD_ACCENT)));
            out.extend(tail);
        }
        Source::Command(i) => {
            if let Some(c) = l.catalog.as_ref().and_then(|c| c.commands.get(i)) {
                out.push((c.clone(), Style::BOLD_ACCENT));
                let path = command_path(&l.path_dirs, c).map(|p| p.display().to_string()).unwrap_or_else(|| "command on $PATH".into());
                out.push((path, Style::MUTED));
                // The real model (`Launcher::primary`/`secondary`, 2026-10-05): Enter holds
                // it open in the configured terminal; Ctrl+Enter runs it detached, no terminal.
                out.push(("enter  run in terminal".to_string(), Style::NORMAL));
                out.push(("ctrl+enter  run in background".to_string(), Style::NORMAL));
            }
        }
        Source::Entry(i) => {
            if let Some(e) = l.entries.as_ref().and_then(|e| e.items.get(i)) {
                out.push((e.entry.clone(), Style::BOLD_ACCENT));
                if let Some(p) = &e.path {
                    out.push((p.clone(), Style::MUTED));
                }
                out.push((String::new(), Style::NORMAL));
                out.push(("enter  run".to_string(), Style::NORMAL));
            }
        }
        Source::Search => {
            let text = l.prefixed().map_or("", |(_, t)| t);
            let tail = [(String::new(), Style::NORMAL), ("enter  search".to_string(), Style::NORMAL)];
            let room = budget.saturating_sub(tail.len());
            let shown = capped_wrap(text, width, room.div_ceil(2));
            let url_budget = room.saturating_sub(shown.len());
            out.extend(shown.into_iter().map(|t| (t, Style::BOLD_ACCENT)));
            out.extend(capped_wrap(&search_url(&l.config.search, text), width, url_budget).into_iter().map(|t| (t, Style::MUTED)));
            out.extend(tail);
        }
        Source::Emoji(offset) => {
            if let Some((emoji, name)) = emoji::at(offset) {
                out.extend(capped_wrap(name, width, budget.saturating_sub(4)).into_iter().map(|t| (t, Style::BOLD_ACCENT)));
                out.push((emoji.to_string(), Style::NORMAL));
                if !l.config.copy.is_empty() {
                    out.push((String::new(), Style::NORMAL));
                    out.push(("enter  copy".to_string(), Style::NORMAL));
                    out.push(("ctrl+enter  copy name".to_string(), Style::NORMAL));
                }
            }
        }
        Source::Clip(i) => {
            if let Some(c) = l.clips.get(i) {
                let tail = [
                    (String::new(), Style::NORMAL),
                    ("enter  copy".to_string(), Style::NORMAL),
                    ("ctrl+enter  pin".to_string(), Style::NORMAL),
                    ("delete  forget".to_string(), Style::NORMAL),
                ];
                let room = budget.saturating_sub(tail.len());
                out.extend(capped_wrap(&c.preview, width, room).into_iter().map(|t| (t, Style::BOLD_ACCENT)));
                out.extend(tail);
            }
        }
        Source::ClipClear => {
            out.push(("Forget every copy".to_string(), Style::BOLD_ACCENT));
            out.push(("pinned ones stay".to_string(), Style::MUTED));
            out.push((String::new(), Style::NORMAL));
            out.push(("enter  clear".to_string(), Style::NORMAL));
        }
        Source::Shell => {
            let text = l.prefixed().map_or("", |(_, t)| t);
            let tail = [
                (String::new(), Style::NORMAL),
                ("enter  run in background".to_string(), Style::NORMAL),
                ("ctrl+enter  run in terminal".to_string(), Style::NORMAL),
            ];
            let room = budget.saturating_sub(tail.len());
            out.extend(capped_wrap(text, width, room).into_iter().map(|t| (t, Style::BOLD_ACCENT)));
            out.extend(tail);
        }
        Source::Calc => {
            out.push((l.query.trim().to_string(), Style::BOLD_ACCENT));
            match &l.calc {
                Some(Ok(a)) => {
                    out.push((a.shown(), Style::NORMAL));
                    if !l.config.copy.is_empty() {
                        out.push((String::new(), Style::NORMAL));
                        out.push(("enter  copy".to_string(), Style::NORMAL));
                        out.push(("ctrl+enter  copy expression".to_string(), Style::NORMAL));
                    }
                }
                Some(Err(e)) => out.push((format!("error: {e}"), Style::ERROR)),
                None => {}
            }
        }
        Source::Tool(i) => {
            if let Some(row) = l.tool_rows().get(i) {
                out.extend(capped_wrap(&row.text, width, budget.saturating_sub(4)).into_iter().map(|t| (t, Style::BOLD_ACCENT)));
                if let Trail::Category(c) = &row.trail
                    && !c.is_empty()
                {
                    out.push((c.clone(), Style::MUTED));
                }
                out.push((String::new(), Style::NORMAL));
                let opens = match row.id {
                    RowId::Category(_) => true,
                    RowId::Entry(e) => l.tools().and_then(|t| t.catalog.entries.get(e)).is_some_and(opens_level),
                    RowId::Choice(..) | RowId::Prompt(_) | RowId::Bind(_) => false,
                };
                // A binding is shown, never run: no key to tell.
                if !matches!(row.id, RowId::Bind(_)) {
                    out.push((if opens { "enter  open" } else { "enter  run" }.to_string(), Style::NORMAL));
                }
            }
        }
        // Unreachable in practice: a `Source::Line` hit only exists in Script mode, and a
        // `Source::Proc` one in the kill list, where `layout()` never reserves a preview panel
        // (`preview` is always `!script`, see `layout`'s doc comment, and both are bare) — this
        // function is never even called with one. Kept empty, not removed, for `Source`'s match
        // exhaustiveness.
        Source::Line(_) | Source::Proc(_) => {}
    }
    out
}

#[cfg(test)]
mod tests;
