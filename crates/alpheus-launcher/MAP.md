# alpheus-launcher: map

The crate's production files as a tree, one line each: the first sentence of the file's own `//!` doc.
A folder's line with a text stands for its `mod.rs`. Read this page before any source; the judge
(`crates/alpheus-arch/tests/it/map.rs`) keeps it true.

```
src/
  lib.rs                   The launcher's pure half: matching, the model and its modes, the Tools menu, and the view
  prefix.rs                The query prefixes of the All mode: `?` searches the web, `:` finds an emoji, `$` runs a shell command
  files/                   The launcher's recent files and folders: their rank, their preview and the Open folder action
    action_row.rs          The actions of a file row: one list, read by the card and by the keys
    rank.rs                Ranking the recent files: the Files mode's list
    row_action.rs          `RowAction`, what a file or symbol row can do
    show.rs                What Open folder runs and the file's URI: the pure half of `show`, no loop and no `App`
    preview/               Quick Look: what the preview pane shows for a recent file
      job.rs               `Job`, one file handed to the preview's loader
      loaded.rs            `Loaded`, a loader's result mailed to the loop
      loader.rs            Quick Look's loader thread, one job at a time, and the model's side of it
      preview_content.rs   `PreviewContent`, what the pane shows for a file
      preview_env.rs       `PreviewEnv`, where the thumbnails are and which mount table says what is remote
      preview_state.rs     `PreviewState`, the preview of an open box: whether it is on and the one file loaded
      regular.rs           The bounded read of a regular file, opened without blocking
      started.rs           `Started`, what asking for a loader came to
      thumb.rs             `Thumb`, a decoded freedesktop thumbnail
  matching/                Matching and ranking: `nucleo-matcher`, then frecency from the history
    hit.rs                 `Hit`, one ranked row: its source, its match score and its frecency
    mode.rs                `Mode`, what the launcher lists: everything, one kind, or one of the lists opened alone
    program.rs             The program an app or a command names: an Exec value's first word, a command's path, a window's app
    query.rs               `Query`, the typed text, the mode and the lists one ranking reads
    source.rs              `Source`, what a hit names: an index into one of the lists, or a row that stands alone
    symbol_rank.rs         The ranking of the symbol picker, by tier and then by fuzzy match
    tool_groups.rs         `ToolGroups`, the Super+X panel's search results grouped by category, with the chip each hit picks
    tool_hit_row.rs        `ToolHitRow`, one candidate of the Tools search, and the order of the choices after their entry
    ranker/                `Ranker`, the matcher's scratch memory and the sort that keeps the top results
      prepare.rs           The helpers of `Prepared::new`: frecency, name order, empty-query order, the class index
      rank_catalog.rs      What `Ranker::rank` does for a `Query`: the per-list facts, the empty query, the app and window scores
      rank_lists.rs        What `Ranker` ranks outside the catalog: symbols, clipboard rows, processes, and a name's marks
  run/                     Activation to argv to the executor: the only place the launcher builds a command line
    argv.rs                The command line of each kind of row: an app, typed shell text, a tool entry, a user's file action
    done.rs                `Done`, what an activation leaves for the glue to do once it has run
    launch.rs              What one activation of the launcher runs with
    perform.rs             An activation carried out: the program looked up, the command started through the executor, the use recorded
    typing.rs              A picked symbol typed into the focused window once the box has closed, and recorded if it started
  state/                   The launcher's state, split by concern: the model, its key rules, the actions and the history
    action_list.rs         `ActionList`, Ctrl+K's open list on a row
    activation.rs          `Activation`, what Enter, Ctrl+Enter or a click asks the run to do
    clip_edit.rs           `ClipEdit`, a change to the clipboard history the launcher asks for
    file_action.rs         `FileAction`, what a file row does
    origin.rs              `Origin`, how the launcher was opened
    outcome.rs             `Outcome`, what a key or a click leaves for the glue to apply
    launcher/              `Launcher`, the launcher's state and every key rule, pure
      choose.rs            Choosing: what Enter, Ctrl+Enter and a click activate, and the clipboard rows' pin, delete and clear
      files.rs             The recent files' part of the model: whether the Files tab and `~` jump exist for this open
      keys.rs              The key rules: `key`, held keys, what one key does in each mode, the prefix a typed query completes
      processes.rs         The kill list: the sampled rows, the question about one process and the signal's outcome
      rank.rs              Ranking: the results of the query in each mode, the refilter that keeps the selection
      tool_from_all.rs     A tool hit of the Mod+Space box: run it, or take the box into the Tools mode
      tool_menu.rs         Tools mode's opening and its state: the catalog, the Keybindings level, the rows, the deliveries
      tool_panel.rs        The Super+X panel of the Tools mode: its size, its letters, its search and its clicks
      tools.rs             Tools mode's keys: the drill, the chips, Enter and the level a key leaves or enters
      session/             What a `Launcher` does during one open: opening, deliveries, selection, the query
        deliveries.rs      What the host delivers after the open (catalog, windows, entries, clips), the selection kept
        flags.rs           The small questions a `Launcher` answers about its kind of box, and the notes it shows
        open.rs            How a `Launcher` is opened: one constructor per kind of box
        query.rs           The query and the mode: switching the mode, the prefix of the query, a changed query
        selection.rs       The selection and the visible page: moving it, stepping it, reading it
    queries/               The launcher's query history for Ctrl+R, opt-in (`query_history`, 0 by default)
      keeps.rs             Which searches the query history keeps: the tabs that keep any, and the rule on one activation
  tools/                   The Tools menu: built-in and user entries behind `alpheus-launch --tools`
    binds/                 The keybinding cheatsheet's parser: the compositor's binds, read, grouped and described
      bind.rs              `Bind`, one key binding as the cheatsheet shows it
      cut.rs               `Cut`, what the bounds left out of a walk
      describe.rs          How a bind reads: its combo, its function and its group header
      dialect.rs           `Dialect`, the compositor whose config the cheatsheet reads
      files.rs             `Files`, how the parser reads the disk
      limits.rs            The bounds of a walk through the compositor's config
      load.rs              The walk through the config's files, each handed to its dialect's parser
      mango.rs             Mango's config lines read as binds, sources, variables and groups
      parse.rs             `Parse`, the state one walk's parsers share
      roots.rs             `Roots`, the files the walk starts from
      sway.rs              Sway's config lines read as binds, variables, includes and groups
    catalog/               The Tools menu's catalog: the built-in table, the rows' `Context` and the merged entries
      availability.rs      `Availability`, whether a built-in is shown, dim or hidden
      blocked.rs           Why a built-in row shows dim instead of running, and the words the row says
      category.rs          `Category`, a group of tools and its look
      choices.rs           `Choices`, the options under an entry
      clip.rs              `Clip`, whether the clipboard history can be shown
      context.rs           `Context`, what the session offers when the catalog is built
      entry.rs             `Entry`, one tool of the catalog
      entry_kind.rs        `EntryKind`, a built-in or a user's entry
      flat.rs              `Flat`, a row of the flat search
      item.rs              `Item`, a row of the root: a tool or a category
      program.rs           `Program`, whether a tool's program is there
      builtin/             `Builtin`, a tool the menu ships with
        builtin_action.rs  `BuiltinAction`, what a built-in tool does
        states.rs          The states of the built-in toggles the daemon already knows
        table.rs           `BUILTINS`, the built-in tools, in the menu's order
    diag/                  The Tools menu's diagnostics tools, pure half: the nmap scans' argv and the `Subnet` seam
      argv.rs              The command lines of the diagnostics
      proc_subnet.rs       `ProcSubnet`, the subnet read from the kernel's route table
      scan.rs              `Scan`, a network scan of the Diagnostics category
      subnet.rs            `Subnet`, the local network a scan sweeps
    nav/                   The Tools menu's levels, rows and confirmation question
      counts.rs            `Counts`, what a read of the states found
      job.rs               `Job`, what the reader's thread is asked
      level.rs             `Level`, where the menu stands below its root
      row_id.rs            `RowId`, what a row of the list is
      state_job.rs         `StateJob`, one toggle whose state is to be read
      step.rs              `Step`, what a key did in the menu
      steps.rs             What moves a Tools level: the state reads, going up, drilling, Enter, the question's answer and its deadline
      tool_action.rs       `ToolAction`, what the glue does for a step
      tool_row.rs          `ToolRow`, a row of the Tools list
      trail.rs             `Trail`, what a row shows at its right
      state/               The parts of `ToolsState` by subject: its panel, chips, Keybindings level and rows
        chips.rs           `ToolsState`'s chips: the fixed choices an entry's row shows in the panel's search, and the one picked
        keybindings.rs     `ToolsState`'s Keybindings level: the bindings held while it is open, its tabs, opening and dropping
        panel_state.rs     `ToolsState`'s Super+X panel: opened at a size, its tabs, and the letters that run a tool
        rows.rs            `ToolsState`'s rows: what the current level lists, a row as a search candidate, its question and breadcrumb
    panel/                 The Super+X command panel's model: its tabs, rows and actions
      action.rs            `Action`, what a tool's card offers
      label.rs             `Label`, a section's title in the panel's list
      line.rs              `Line`, a row of the list as the pane places it
      page.rs              The pane's page: its height in eighths and the rows that fit
      panel_row.rs         `PanelRow`, one row of the panel's list
      recent.rs            The tools run last, from the launcher's history
      slot.rs              `Slot`, where a row sits in the pane
      tab.rs               `Tab`, a tab of the panel's strip
    read/                  The Tools menu's reader of each entry's `state`, `choices_cmd` and the wallpaper folder
      job_event.rs         `JobEvent`, what a read sends back, and the read itself
      spawn.rs             The one thread that reads the tools' states and choices
      why.rs               `Why`, why a tool's state or choices could not be read
  view/                    The launcher drawn as rows of cells, every mode as the command panel's sheet
    binds.rs               The Keybindings level drawn in the command panel's box
    box_layout.rs          `BoxLayout`, the cells of the launcher's box, and how it is sized on an output
    click.rs               `Click`, what a pointer hits in the box
    glyph_check.rs         `GlyphCheck`, whether the fonts draw a text
    hints.rs               `Hint`, a footer's offer of keys, and the capsules it is drawn in
    icons.rs               The glyphs of the rows that have no icon of their own
    render.rs              The box's rows: the command panel's sheet, or the Tools list below its root
    rows.rs                The box's rows: the modes row, the input row, and the result, process, tool and entry rows
    panel/                 The command panel drawn from a `Sheet`: search field, tabs, list, card and footer
      card_actions.rs      The action lines of a card: the picked one banded, each one's keys in capsules at the right
      chips.rs             `ChipLine`, a row's fixed choices laid out and drawn as chips, and what a press on the panel hits
      files.rs             The launcher's recent files as rows and a card
      launcher.rs          The launcher's modes read as a `Sheet`: All, Apps, Windows, Commands and the prefixes' rows
      launcher_cards.rs    The card beside the selected row, one builder per source that has one
      launcher_items.rs    The rows of the launcher's list that need more than a name: a symbol and a process
      launcher_text.rs     What the launcher's panel says in words: the footer's keys, the empty list, the empty field
      layout.rs            Where the rows of a sheet's list lie, in eighths of a row
      list_row.rs          The list pane's rows: a section label and an item on two lines, tile, name, trail
      tab_fit.rs           Which tabs of the strip fit in a box, and from which one the strip starts
      tools.rs             The Super+X menu read as a `Sheet`
    sheet/                 What the command panel draws, as data: a search field, a tab strip, a list beside a detail card, a footer
      card.rs              `Card`, the detail card at the right of the list
      card_action.rs       `CardAction`, one action line of the card
      chips.rs             `Chips`, a row's choices and the one picked
      field.rs             `Field`, the search field's line
      item.rs              `Item`, a result's row
      look.rs              `Look`, which of the two drawings a sheet takes
      sheet_row.rs         `SheetRow`, one row of the list pane
      tile.rs              `Tile`, the coloured square behind a row's glyph
      trail.rs             `Trail`, what a row shows at its right
```
