# Prior art: making features findable

Step 1 of the UX passes (`docs/superpowers/specs/2026-12-19-ux-passes-design.md`). How other
shells, bars and editors let a user find what exists. Ideas only, no dependency. Items marked
*(unconfirmed)* were not checked against a primary source. Ironbar and ashell showed nothing
specific; GNOME Shell and COSMIC only in the items that name them.

## Key-help overlay, drawn on demand

niri binds `Mod+Shift+/` to `show-hotkey-overlay`, a modal list of "Important Hotkeys". Each bind can
carry a `hotkey-overlay-title`; a `null` title hides it, so the list is curated, not a dump
([niri key bindings](https://niri-wm.github.io/niri/Configuration%3A-Key-Bindings.html)). It can also
show once at startup, with `skip-at-startup` to stop that *(unconfirmed)*. DankMaterialShell has a
searchable keybinds cheatsheet fed by per-compositor providers (release notes v0.4.3, v1.4.0).
alpheus already has one: the Tools menu's Keybindings entry reads Mango's or Sway's config. The
lesson is curation and a title per bind, and that the overlay must be reachable by a key a newcomer
is told about.

Cost: static. Drawn when opened, nothing resident.

## The delayed key popup (which-key)

which-key (Neovim, Emacs) shows, after a prefix key and a pause, the keys that can follow, each with
a description ([which-key.nvim](https://github.com/folke/which-key.nvim)). Helix does the same
*(unconfirmed)*. The pause needs an idle timer, which alpheus refuses. The timer-free form is a menu
that opens at once on its key and is its own legend: Super+X already works that way.

Cost: static without the delay; resident with it (a timer), so not with it.

## Help in the empty field, or on a help character

KRunner's help runner: typing `?` or `help` lists every runner with its syntax, from each runner's
own metadata ([MR 1102](https://invent.kde.org/plasma/plasma-workspace/-/merge_requests/1102)). A
KDE bug asked for a visible help button because `?` itself was hard to find
([bug 433636](https://bugs.kde.org/show_bug.cgi?id=433636)). COSMIC's launcher lists its prefixes on
`?` *(unconfirmed)*. For alpheus: a placeholder in the empty launcher field naming the prefixes, or
a row per prefix on the empty query, built from the same table that routes the prefixes. `?` is
taken by web search here, so the help must live elsewhere (the placeholder, or another character).

Cost: static. The field is already drawn.

## A footer of keys in every surface

The common pattern of terminal programs (lazygit, htop, ratatui apps): one line at the bottom with
the keys valid now. alpheus's launcher and Tools menu already draw one (`view.rs`, `Hint`), changing
with the selected row. Secondary actions (`Ctrl+Enter`, `Delete`, `Shift+Enter`) are the ones a
footer must carry, because nothing else reveals them. Waybar and i3status-rust leave click, scroll
and alternate formats to the manual
([i3status-rs(1)](https://man.archlinux.org/man/i3status-rs.1.en)): the anti-example.

Cost: static.

## First-run welcome and "what's new"

KDE's Plasma Welcome runs once at first login and, with `--post-update`, after an upgrade
([plasma-welcome](https://github.com/KDE/plasma-welcome)); a Plasma 6 bug showed it at every boot
([bug 481997](https://bugs.kde.org/show_bug.cgi?id=481997)): the "seen" mark must be written
reliably and keyed on the version. GNOME Tour is a first-login walkthrough *(unconfirmed trigger)*.
For alpheus: a one-line state file holding the last version greeted, compared once at daemon start;
on a difference, one notification or card pointing to the keys and the changelog, the file written
at once; the same screen on demand from the CLI or the control center.

Cost: config (a state file and one comparison at start); no timer, nothing resident after.

## Explaining what is off or missing

Waybar hides a module whose format is empty and offers `format-disabled`; the user is told nothing
([waybar(5)](https://man.archlinux.org/man/waybar.5)). Desktop settings panels keep the toggle
visible, greyed, with a subtitle such as "No adapter found" *(unconfirmed wording)*. For alpheus:
where a feature depends on a missing tool, device or protocol, keep the row and show a one-line
reason with the fix, computed where the probe already runs. A "what is off and why" list in the
control center (a doctor page) reusing the existing probes, drawn on demand.

Cost: static for the reason line; the doctor page static too (on demand, existing probes).

## Secondary actions of the bar

Bars expose middle click, right click and the wheel only in their manuals. alpheus's tooltips
already say what a module's glyphs mean (`bar.md`, Tooltips); they could add the clicks in a second
line, built from the same table as the click dispatch, created on hover only like today.

Cost: static (the tooltip already exists and has its hover timer).
