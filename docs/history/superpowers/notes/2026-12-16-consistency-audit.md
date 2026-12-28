# alpheus: user-facing consistency audit (read-only)

Base: `.worktrees/cleanup` at 02fdba57 (branch chore/cleanup). Nothing was built, run or edited.
Ranked by how much each one would bother a daily user. "Product" means the fix changes what
users see and needs the owner's choice. "Correction" means a doc fix, a wrong word, or a gap
with only one sensible fix.

---

## A. Reaching things: bar clicks, the quick panel, verbs, the Tools menu

### 1. Each way into the quick panel opens it differently (the owner's case, and wider than reported) [Product]
- **Where:** `crates/alpheus-daemon/src/quick/mod.rs:109-138` (`Focus`) and `:561-571` (`Quick::new`); `shield/app.rs:583-599`; `features/launcher/tools/catalog.rs:133-138`; `alpheus-common/src/launcher_ipc/verbs.rs:152`.
- **What happens:**
  - **Volume module:** the whole panel opens, with the Volume row selected. The outputs detail stays closed.
  - **Network module:** the Wi-Fi detail opens, but only once the Wi-Fi state arrives (`focus_pending`). The rows show first, then the panel jumps to the detail.
  - **Bluetooth module:** the Bluetooth detail opens at once.
  - **Shield module:** the whole panel opens with the Shield row selected, and no detail. The doc comment says "Nothing opens".
  - **Tools › Shield** (`quick.shield`): opens the Shield **detail** (`shield_open_detail`). So the same word, Shield, does two different things depending on where you click it.
  - **`--quick`** with no word opens on the first row. The other words are `sound`, `wifi`, `bluetooth` and `vpn`, and each behaves like the matching module. There is no `shield`, `dnd` or `battery`.
  - **Tools menu:** it offers Sound, Wi-Fi, Bluetooth, VPN and Shield, but **no entry for the whole panel**.
- **Why it bothers:** inside a detail the rows are hidden and only Esc or ← brings them back. So the full menu "lives" behind the volume icon only.
- **Prior art:**
  - GNOME's system menu: one click anywhere on the status area opens the whole menu. Wi-Fi, Bluetooth and the others expand in place.
  - macOS Control Center: one icon opens everything. Each separate menu-bar item opens only its own small menu.
  - ashell: every system indicator opens the same settings menu, with sub-menus expanding inline.
- **Fix (recommended):** one rule for every module that opens the panel (volume, network, Bluetooth, Shield, and battery, see #2):
  - Open the **whole panel** with that module's row selected and scrolled into view. Never auto-open a detail.
  - Enter or → opens the detail, as it already does.
  - Make `--quick <word>` and the Tools entries follow the same rule: select the row, don't open the detail.
  - Add a plain "Quick settings" Tools entry for the whole panel.
- **Alternative,** if the owner wants a direct jump to the Wi-Fi list: keep the details, but draw a `‹ All settings` header row in every detail. A click or ← on it returns to the rows. Also make Shield match: either all four open their detail, or none does.

### 2. The battery module skips the panel's Battery row [Product]
- **Where:** `modules.rs:213-220` (`tab: Some("home")`, no popup); `docs/configuration.md:120`.
- **What happens:** a left click on battery opens the control center's **Home** tab. Yet the quick panel has a Battery row with a detail (health, limit, "Charge to 100 %"). The same row and button live in the control center's **Power** tab (quick-settings.md:62-71).
- **Fix:** with `quick` in `modules`, a left click on battery opens the panel on the Battery row, as #1. The right click opens the **Power** tab, not Home.

### 3. The right button means something different on almost every module [Product]
- **Where:** `actions.rs:126-145`; `docs/features/bar.md:107-113`.
- **What happens:**
  - **Volume, network, Bluetooth with `quick`:** right click opens the control center tab.
  - **Volume without `quick`:** right click **mutes**. Turning the quick panel on therefore removes mute from the mouse (it's left only inside the panel).
  - **Resources:** right click runs btop.
  - **Shield, media, privacy, timer, clock, bell, power:** right click does nothing.
  - **failed and battery:** the **left** click opens a tab.
  - **Middle click:** do-not-disturb on the bell, pause on the timer, play/pause on media, mic mute on privacy. Nothing on volume.
- **Fix:**
  - Middle click on volume = mute, always. This is the common bar convention, and it survives the quick panel.
  - Right click = "the full app" on every module that has one: its control center tab (Shield → the Network tab, battery → the Power tab), btop on resources.
  - Write this as a single rule in bar.md.

### 4. The Shield glyph does nothing without `quick` [Product, small]
- **Where:** `modules.rs:168-174` (`popup_needs_quick`, no `tab`); `docs/features/shield.md:104`.
- **What happens:** without `quick`, volume, network and Bluetooth fall back to their control center tab. Shield has no fallback, so the click is dead.
- **Fix:** give Shield `tab: Some("network")`, since the Network tab has the Shield row (`alpheus-center/src/app/tab.rs:81`).

### 5. Some popups can't be opened from a key [Product]
- **Where:** `docs/cli.md:99-125`; `alpheus-launch/src/lib.rs:105-168`.
- **What happens:**
  - These have a verb: the quick panel (`--quick`), the ⏻ menu (`--power`), the timer (`--timer popup`), notes, the clipboard, Tools.
  - These have **no verb and no Tools entry:** the notification panel (only `--clear-notifications` exists), the calendar, the media popup, the privacy popup, the resources popup.
- **Why it bothers:** a keyboard user can't open the notification centre. GNOME has Super+V, macOS has a key, swaync has `swaync-client -t`.
- **Fix:** one `--popup <module>` verb (or `--notifications`, `--calendar`, `--media`), plus a Tools entry for the notifications panel.
- **Also, the verb shapes are uneven:**
  - `--clear-notifications` is verb-noun; `--clipboard-clear` is noun-verb.
  - `--timer popup` is a sub-word; `--power` and `--notes` are bare toggles.
  - **Fix:** settle on one shape (e.g. `--notifications-clear`, keeping the old name as an alias).

### 6. `--quick` and the Tools menu cover different panel sections [Product, additive]
- **Where:** `verbs.rs:152-163`; `tools/catalog.rs:133-142`.
- **What happens:** `--quick` takes sound, wifi, bluetooth and vpn. There is no `shield` (Tools has one), no `dnd` (Tools only toggles it, so the six-choice duration detail can't be reached by key), and no `battery`.
- **Fix:** add `--quick shield|dnd|battery`, and route Tools' `quick.shield` through the same verb.

### 7. The Voice tab and voice actions are missing from the Tools menu [Product, additive]
- **Where:** `tools/catalog.rs:143-147`; `docs/superpowers/specs/2026-12-01-menus-unify-design.md:142`.
- **What happens:** the "Control center" category lists Home, Power, Displays, Theme and Diagnostics. The menus-unify decision dropped Sound, Network and Bluetooth because the quick panel covers them, and that's fine. But Voice was added later and has no quick equivalent, no bar module and no Tools entry. Read aloud and dictation (`--read selection`, `--dictate`) have no Tools entries either. That makes the 9th tab reachable only from inside the control center or through `--center voice`.
- **Fix:** add `tab.voice` and "Read selection" / "Dictate" entries, shown only when `[voice] tts` / `stt` are set.

### 8. Session actions behave differently on three surfaces [Product]
- **Where:** `alpheus-common/src/backends/power.rs:217-237`; `docs/features/control-center.md:766-840`; `docs/features/power.md:42-76`; `docs/features/quick-settings.md:81-83, 294-298`; `quick/keys.rs:140-142`.
- **Quick panel buttons:**
  - Lock and Log out run at once.
  - Reboot and Power off ask `Reboot? ⏎` (0.4 s to 3 s).
  - No countdown. **Enter only** (Space does nothing on the session row).
- **⏻ menu:**
  - The same question, plus `[power] countdown`, the digits 1 to 9, `[[power.entry]]` rows, and Enter **or Space**.
- **Control center Power tab:**
  - A modal dialog, Cancel/Confirm, with the focus on Cancel.
  - **Log out asks** there, but not anywhere else.
  - Its questions are worded `Restart the computer?` and `Shut down the computer?`, while the button labels say `Reboot` and `Power off`.
  - It has a **Suspend** button (`systemctl suspend`), although power.md:42 says "alpheus never handles sleep, so the menu has no suspend". `[bindings]` and `[[power.entry]]` refuse the word `suspend`, but launcher.toml's `[[tools.entry]]` refuses nothing.
- **`[power] builtins = false`:** hides the rows in the menu and the control center, but not in the quick panel.
- **Fix:**
  - One confirmation rule everywhere: the same set of actions asks, and the countdown applies wherever Power off runs.
  - Space activates on the quick session row too.
  - One wording (`Reboot?` / `Power off?`).
  - A decision on Suspend: drop it, or document the exception in decisions.md.
  - One rule for `builtins`.

---

## B. Keys

### 9. The same chord does different things on different surfaces [Product]
- **Ctrl+P:**
  - In the quick panel, launcher, media, notifications panel and ⏻ menu, Ctrl+P/Ctrl+N move the selection.
  - In the control center, **Ctrl+P opens the palette** and Ctrl+N does nothing (`alpheus-center/src/app/keymap.rs:150-175`).
- **Ctrl+W:**
  - In the launcher it erases a word (launcher.md:236).
  - In notes it **closes the tab** (notes.md:108). A user who erases words by habit closes a note tab; it asks only when the tab has text.
- **Tab:**
  - In the launcher it cycles **modes**.
  - In the Tools menu it switches **tabs, wrapping**.
  - In the ⏻ menu, timer and resources popups it **moves the selection**.
  - In the polkit card it **changes identity**.
  - In the quick panel and the media popup it does nothing.
- **Ctrl+Enter:**
  - In the launcher it runs detached, copies a symbol's name, or reveals a file.
  - In the clipboard it pins.
  - In notes it ticks a box.
  - In the kill list it arms kill.
- **Fix:**
  - Write a one-page key grammar (docs/features/README.md or STYLE.md) and align new work to it.
  - Concretely: add Ctrl+N/Ctrl+P (or Ctrl+J/Ctrl+K) navigation in the control center lists, and move the palette to Ctrl+K or Ctrl+Shift+P.
  - In notes, keep Ctrl+Backspace for erasing a word and move tab close to Ctrl+Shift+W, or make Ctrl+W always ask.
  - Give Tab one meaning in popup lists (move the selection) and add it to the quick panel and media.

### 10. Popups differ on what's selected at open, whether hover selects, and whether lists wrap [Product, low]
- **Where:** power.md:48-51; timer.md:109-113; resources.md:67-69; media.md:45-49; quick-settings.md:285-291; tools-menu.md:54.
- **What's selected at open:**
  - ⏻ menu: nothing; ↓ picks the first row.
  - Timer and the quick panel: the first row.
  - Notifications panel: the newest entry.
- **Hover:** selects in the ⏻ menu, timer and resources popups. Explicitly does nothing in media. Not stated for the quick panel.
- **Wrapping:** lists never wrap, except the Tools tabs.
- **Fix:** select the first row at open and hover-selects in every bar popup. Keep "no wrap" (it's already the majority).

### 11. Ctrl+U clears a password field in some places only [Correction]
- **Where:** `crates/alpheus-card/src/field.rs:145-155` (`Key::Text(c) if c.is_control() => None`); lock.md:28; quick-settings.md:117.
- **What happens:**
  - Lock screen: Ctrl+U clears, and Esc clears too.
  - Quick panel Wi-Fi password: Ctrl+U clears.
  - polkit, keyring and pinentry cards: Ctrl+U is swallowed, and Esc **cancels**.
- **Fix:** Ctrl+U clears the field on every card (Esc keeps its cancel meaning there, which is right for a prompt).

### 12. Quick panel "Power profile" row: the affordance is wrong [Correction]
- **Where:** `quick/draw.rs:176-181`; `quick/keys.rs:133`.
- **What happens:** the row draws `Balanced ›`. Everywhere else `›` means "→ opens a detail", but here only Enter works (it cycles). →, ← and Space do nothing. The headset row next to it cycles and draws `‹ Hi-Fi ›`.
- **Fix:** draw `‹ Balanced ›` and accept Space, Enter, ← and →, as the headset row does.

---

## C. Words

### 13. "Power profile" vs "Energy profile" [Correction]
- **Where:** quick/draw.rs:179 and osd/mod.rs:525 say "Power profile"; alpheus-center/src/ui/tabs.rs:175 and app/labels.rs:29 say "Energy profile".
- **Fix:** use "Power profile" everywhere (it's also GNOME's word).

### 14. Shutdown vocabulary [Correction]
- **What the UI says:**
  - Button: "Power off".
  - Control center question: "Shut down the computer?"
  - Tools entry: "Schedule shutdown".
  - Warning notice: "Powering off in 1 min".
  - Failure notice: summary "Shutdown", body "Shutdown failed" (timer/shutdown.rs:196,217).
  - "Reboot" vs "Restart the computer?"
- **Fix:** keep Power off / Reboot as the action words everywhere ("Schedule power off", "Power off failed", "Reboot?").

### 15. Control center tab names have three spellings [Correction]
- **Where:** `alpheus-center/src/app/tab.rs:45-138`; tools/catalog.rs:146.
- **What happens:**
  - The tab titles are "BT", "Diag" and "Theme".
  - The slugs and the doc are bluetooth, diagnostics and appearance.
  - The Tools entry is named "Diagnostics" and described as "Open the control center's Diag tab".
- **Fix:** either full titles in the rail (it has room: 84+ columns), or keep the short ones and use them in Tools too. The owner should pick one.

### 16. Notices word the same kind of event differently [Correction]
- **Failed-units notice:** says **"Open Diag in the control center"** but has **no action**, so clicking it only dismisses it (failed/mod.rs:101-116).
- **Notices that do act:** the portal and shutdown notices say "Click to …" and do what they say.
- **Failure bodies use three shapes:**
  - "Capture failed"
  - "Not copied: the copy command failed"
  - "The command failed or was cancelled." (a full sentence with a period, in shield/mod.rs:138)
- **Fix:**
  - Give the failed-units notice a default action that opens the Diag tab, or reword it to "See the Diag tab". Same idea for "Battery low": an action that opens the Power tab.
  - Pick one failure shape: "<thing> failed", no period.

### 17. Doc wording: Esc vs Escape, British vs American spelling [Correction, trivial]
- "Escape closes" (notifications.md:61, privacy.md:58, lock.md:28) vs "Esc" everywhere else.
- "recogniser" (configuration.md [voice] stt) vs "recognizer" ([captures] ocr); "authorisation" vs mostly -ize spellings.
- **Fix:** pick one of each in STYLE.md.

---

## D. Configuration

### 18. `[]` means opposite things depending on the key [Product]
- **Where:** configuration.md:120, 286-288, 121, 413.
- **What happens:**
  - `[actions] open_tab = []` means "the default: the managed window".
  - `[quick] wifi_more`, `vpn_more`, `mixer = []` means **hide** (absent means the managed window).
  - `[actions] resources = []` removes the row.
  - `[network] portal = []` turns it off.
- **Fix:** absent = default, `[]` = off, everywhere. `open_tab` would then need "absent" as its default.

### 19. Session commands live in `[quick]` but serve five surfaces [Product]
- **Where:** configuration.md:282-285, 296-307.
- **What happens:** `lock`, `logout`, `reboot` and `poweroff` are in `[quick]`, yet the ⏻ menu, the control center, Tools (Lock), and the timer's scheduled shutdown (`[quick] poweroff`) all use them. `[power]` holds only the menu's own rows and the countdown.
- **Fix:** move them to `[power]` (or a new `[session]`), and read `[quick]` as a fallback alias for one release.

### 20. Sleep refusal differs between command keys [Correction]
- **Where:** configuration.md:142-147 (`[bindings]`), :319-327 (`[[power.entry]]`); launcher.toml `[[tools.entry]]`.
- **What happens:**
  - `[bindings]` refuses whole words: suspend, hibernate, hybrid-sleep, rtcwake, zzz, and `systemctl` / `loginctl sleep`.
  - `[[power.entry]]` refuses **substrings**: suspend, hibernate, hybrid-sleep, dpms, power-off-monitors, wlopm. It does not refuse rtcwake or zzz.
  - `[[tools.entry]]` refuses nothing.
  - The control center has a Suspend button (#8).
- **Fix:** one shared checker in alpheus-common, applied to every user command that's meant to be refused, or a decision that the rule is only best-effort per surface.

### 21. The copy and type commands are split across files [Product]
- **What happens:**
  - launcher.toml `copy` is used by captures (a bar.toml feature) and notes.
  - config.toml has its own `[diagnostics] copy`.
  - Typing is set twice: `[voice] type` (default `["wtype","-"]`) and launcher.toml `type` (default `[]`, so typing a symbol is off by default while dictation types by default).
- **Fix:** one `copy` and one `type` in a shared place (or bar.toml's top level). The control center and voice read them; their own keys become overrides.

### 22. Features turn on in five different ways [Product, low]
- **What happens:**
  - `[clipboard] enabled = true` (the only `enabled` key in bar.toml).
  - A module in `modules`.
  - The presence of a key: `[shield]` flag/on/off, `[voice] tts`, `[wallpaper] dir`, every `[auto]` key.
  - Feature-named booleans: `[quick] airplane`, `kbd_backlight`, `[clock] calendar`.
  - Also: `[wallpaper]` is in launcher.toml although the daemon draws it, while `[clipboard]` and `[captures]` are in bar.toml.
- **Fix:** at least document the rule in configuration.md's intro. In the long run, consider `[clipboard] history = true` and moving `[wallpaper]` to bar.toml.

### 23. Path keys accept `~/` in some places only [Correction]
- **What happens:** `[captures] dir`, `[wallpaper] dir`, `[voice] lexicon` and `[tools] binds_files` accept `~/…`. The `*_dir` keys (backlight_dir, kbd_backlight_dir, rfkill_dir, drm_dir, dev_dir, proc_dir) are absolute only. The Type column says "path" for some and "absolute path" for others with the same bounds.
- **Fix:** make the Type column consistent. The `*_dir` keys are test seams, so leaving them absolute-only is fine.

### 24. The bar's volume wheel ignores `[quick] step` [Product, small]
- **Where:** actions.rs:97-98, a fixed `5%+`; configuration.md:278.
- **Fix:** make the bar wheel use `[quick] step` too.

---

## E. Docs that no longer match the code (all Correction)

25. **docs/features/tools-menu.md:25** says "The table has 48". `BUILTINS: [Builtin; 45]` (catalog.rs:132).
26. **docs/configuration.md:1087** lists `tab_1`…`tab_8`. Voice is `tab_9` (action.rs:293; nine `GoTab`s).
27. **docs/features/control-center.md:136-139**: the hue list omits Voice (`accent2`, ui/rail.rs:45).
28. **docs/features/control-center.md:334** puts the "#### Shield" subsection under **Sound**. Shield is in the **Network** tab (app/tab.rs:81), as quick-settings.md:80-81 says.
29. **docs/features/bar.md:107-110**:
    - It says "the other button — the right one, or the left one on a module with no popup — opens the matching tab". That's false for media, privacy, Shield, timer, clock, bell and power (the right click does nothing), for resources (it runs btop), and for volume without `quick` (it mutes).
    - **quick-settings.md:279-280** and **shield.md:23** also include Shield in "the right click opens the control center's tab". Shield has no tab.
30. **docs/features/failed.md:32** says the click goes "through `[actions] open_tab`". The default is now the managed window (configuration.md:120).
31. **docs/cli.md:221-223**: the 250 ms debounce list omits `--power`, but `power/app.rs:145` debounces it. power.md doesn't mention it either.
32. **Tools `quick.sound`** is described as "Set volume and output in quick settings", but it opens on the Volume row with the outputs detail closed.

## F. Scripting

33. **Exit codes when a module is off differ** (cli.md:215-217) [Product]:
    - Exit 0: `--quick`, `--osd`, `--failed-refresh`.
    - Exit 2: `--timer`, `--dnd`, `--clear-notifications`, `--shield`, `--clipboard-clear`, `--capture`, `--power` (no rows).
    - A script can't tell "nothing happened" from "done".
    - **Fix:** exit 2 with a fixed message everywhere, or exit 0 everywhere and document it once.

---

## Suggested first batch (low risk, high visibility)
#1 (one opening rule, plus a Tools "Quick settings" entry), #2, #3's middle-click mute, #12, #13, #14, and every item of section E.

## Answered by the owner (2026-12-16)

- **Entry points of the quick panel:** a dedicated bar button (the `quick` module draws a settings glyph, `[quick] glyph`; left click opens the whole panel, right click the control center). The modules keep opening their own section, harmonised: Shield and Tools › Shield like the others; the network opens the Wi-Fi detail at once (no jump, `…` until the list); a plain "Quick settings" entry in Tools.
- **Mouse rule for every module:** left = the module's popup; right = its control-center tab (Shield → Network, battery → Power), else nothing; middle on volume = mute, always; left on battery = the panel on its Battery row. The user's own `[bindings]` still win.
- **Session actions aligned:** "Power off" and "Reboot" everywhere; a question before Reboot and Power off only, never before Lock or Log out; no Suspend button in the control center; `[power] builtins = false` hides the session rows in the quick panel too.
- **Keyboard reach, all added:** `--quick shield|dnd|battery`; `--popup <module>`; a Voice entry in the Tools menu; a key-grammar page with the obvious fixes (Ctrl+U clears every card's field; ← → change the power profile).
- Not yet decided (later): the config key renames (18, 19, 21, 22), the verbs' exit codes (33), the bar wheel step (24).

## Answered by the owner (2026-12-17)

- **#15 tab names:** full names everywhere: "Bluetooth", "Diagnostics", "Appearance" in the rail, Tools and the docs.
- **#16 notices:** a click on "Failed units" opens the Diagnostics tab, a click on "Battery low" opens the Power tab, as the portal and shutdown notices do; every failure reads "<thing> failed", no period.
- **#10 popups:** every bar popup selects its first row at open (the newest entry in the notifications panel) and hover selects; lists still never wrap.
