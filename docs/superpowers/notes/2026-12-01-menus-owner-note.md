# What the owner sets for the managed window

For the owner, 2026-12-01. alpheus does not edit any of these files: they are your system
configuration, the change is yours to make (`AGENTS.md`).

## 1. Floating rule for app id `alpheus`

The control center is one terminal window with the app id `alpheus`. Without a rule it tiles.
Copied from `docs/compositors.md` ("The control center's window"):

- Sway: `for_window [app_id="alpheus"] floating enable, resize set 900 600, move position center`
- Mango: `windowrule=isfloating:1,width:900,height:600,appid:alpheus`

**The Mango rule is UNVERIFIED.** It is reasoned from the rule syntax of a Mango release, never run:
the syntax changes between releases. Please check it on your Mango (does the window float, at
900x600, centred?) and tell me the line that works so the page can say it as verified.

## 2. The key

Bind Super+A to `alpheus-launch --center` (one press opens, the next closes, a press on another
tab's door switches). `alpheus` with no terminal asks the same window, so binding `alpheus` works
too; `alpheus-launch --center <tab>` opens on a tab (`sound`, `network`, `bluetooth`, `home`,
`displays`, `appearance`, `power`, `diagnostics`).

## 3. The terminal: `foot`, not `footclient`

`launcher.toml`'s `terminal` must be `foot` (the default `["foot", "-e"]`), not `footclient`. The
daemon starts the terminal and closes or focuses only that process's window. With `footclient` the
process it starts hands the window to the foot server and exits at once, so the daemon cannot tell
which window is its own: each press opens a new window and there is no toggle. A terminal outside
the known table (`foot`, `kitty`, `alacritty`) behaves the same way (it still opens the window, but
loses the app id or the theme).

Also, the theme reaches the window only through a `foot` that knows the `[colors-dark]` section;
a foot older than that section is not served (the window opens uncoloured, which loses nothing else).

## 4. bar.toml keys that keep the old behaviour

The defaults changed; a key you set keeps running your command as given:

- `[quick] wifi_more`, `vpn_more`, `mixer`: unset, `More…` and `Mixer…` open the managed window on
  the network tool, the connection editor and the mixer. Set, they run your command unchanged;
  `[]` still hides the row. The previous default was the launcher's terminal plus `nmtui`,
  `nmtui-edit` or `wiremix`.
- `[actions] open_tab`: default now `[]` (the managed window). Set (for example
  `["alpheus", "--tab", "{tab}"]`, the old default, or `["alpheus-toggle", "{tab}"]`), it is run as
  given and the managed window is not asked for a bar click or a Tools menu tab entry.

If your bar.toml carries one of these four keys, check whether you still want it: removing it is
what moves that door to the managed window.

## 5. Tools menu

The Sound, Network and Bluetooth tab entries are gone from the Tools menu (the quick settings'
Sound, Wi-Fi and Bluetooth entries stay, each with its letter); a recently used one stays in the history as a score no row
uses, never shown. A `[tools] hide`, `root` or `keys` entry in launcher.toml that names one of the three
is noted once in the log as an unknown id and ignored; remove it at your leisure. Home, Power, Displays, Theme and
Diagnostics stay.
