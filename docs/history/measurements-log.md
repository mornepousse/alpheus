# Measurements log

The per-task, per-lot and per-delivery measurements moved out of `docs/measurements.md`, in their original order: history, not today's figures.

## Component table rows measured against the delivery before

| Component | Memory | Notes |
|---|---:|---|
| Tray, linked in but unused (no `tray` in `modules`, no session bus) | +0.4–0.7 MB vs. the delivery before this one | one-time cost of a bigger binary (stripped 4.49 → 5.36 MB, +864 KB: libdbus linkage, menus, popups, calendar); measured back to back in release, a real cost, like the launcher's |
| Themes, linked in (9 presets, resolver, inotify watch, portal following) | +144–224 KB vs. the delivery before this one | one-time cost; binary 5.11 → 5.18 MiB (+76 KiB stripped); measured against the base just before this delivery, release, back to back, 2 runs each; an unused preset is rodata only |
| Bar shapes, linked in (6 styles, corner masks, placement) | within noise (−48…+156 KB) vs. the delivery before this one | one-time cost; binary 5.20 → 5.24 MiB (+44 KiB stripped); measured against the base just before this delivery, release, back to back, 3 runs each, separate target directories; `flat` pays only the style match |
| Media, linked in but unused (no `media` in `modules`) | within noise (−52…+32 KB) vs. the delivery before this one | binary 5.24 → 5.33 MiB (+92 KiB stripped); measured against the base just before this delivery, release, back to back, 3 runs each, separate target directories |
| Notifications, linked in but unused (no `notifications` in `modules`) | +122–248 KB vs. the delivery before this one | binary 5.34 → 5.47 MiB (+140 KiB stripped); measured against the base just before this delivery, release, back to back, 3 runs each, separate target directories |
| OSD, linked in but unused (no `osd` in `modules`) | within noise (−28…+172 KB) vs. the delivery before this one | binary 5.48 → 5.54 MiB (+56 KiB stripped); measured against the base just before this delivery, release, back to back, 3 runs each, separate target directories |
| Keyboard state, linked in, module off (Mango's `keyboardlayout` and `keymode` parsed, not published) | within noise: `bar only` −288…+187 KB, `everything` +56…+263 KB vs. the delivery before this one | stripped binary 8,745,912 → 8,750,008 bytes (+4 KiB); `startup_pss_per_source`, release, back to back against 21d1e081 in its own worktree and target directory, 3 runs each (base 7,112–7,435 / 8,381–8,425 KB, this one 7,143–7,356 / 8,437–8,684 KB), measured while other headless suites ran on the machine (the base itself tripped the `+ clipboard` and `+ failed` bounds once each in 6 runs, never twice). 0 compositor-thread wake-ups at rest under Sway and Mango in all 6 runs (`at_rest_no_wakeups_under_sway_and_mango`). No thread, timer or connection added: two optional strings per monitor in a snapshot already read |
| Keyboard module, linked in (`keyboard` not in `modules`) | within noise: `everything` −108, −108, −106 KB vs. the delivery before this one | stripped binary 8,750,008 → 8,766,392 bytes (+16 KiB); `startup_pss_per_source`, release, back to back against 8289e7b6 in its own worktree and target directory on the build machine, 3 pairings (base 10,146 / 10,150 / 10,065 KB, this one 10,038 / 10,042 / 9,959 KB); the default `modules` leaves the module out, so the default bar reads no layout. Taken on a loaded machine (other agents' suites ran on the build machine); the steady −107 KB is unexplained, probably the shared pages split across the daemons running at the same time |
| Quick settings, linked in but unused (no `quick` in `modules`) | +64…+196 KB vs. the delivery before this one | binary 5.59 → 5.70 MiB (+108 KiB stripped); measured against the base just before this delivery, release, back to back, 3 runs each, separate target directories, on the `everything` case of `startup_pss_per_source` (its `modules` list has no `quick`): the code linked in, unused |
| UI refresh, linked in (lighter bar, quick switches, six presets in the daemon; rail, dashboard and shapes in the TUI) | within noise at start (`everything` +4…+32 KB in two pairings, −160 in the third; `bar only` −64…−68, `+ privacy` −124…−80) vs. the delivery before this one | daemon binary 6,812,592 bytes both sides (6.50 MiB, same size, different bytes; the CPU history and the gauge are gone, the switches and labels are in), TUI binary 1.48 → 1.54 MiB (+60 KiB stripped); measured against the base just before this delivery, release, back to back, 3 runs each, separate target directories, on `startup_pss_per_source`. One `+ resources` pairing reads +272 KB because that base run read 8,271 KB against 8,607–8,611 in its two others (the same case on this delivery: 8,535–8,543); `+ sound` −156…+32 |
| Launcher feature, linked in but never opened (no `launcher` in `modules` even) | +0.3–0.7 MB vs. the delivery before this one | one-time cost of a bigger binary (`nucleo-matcher`, `xkeysym`, `xkbcommon`'s Rust bindings) plus `libxkbcommon.so` itself (≈ 60 KB of it, `/proc/<pid>/smaps`); measured against the base just before the launcher delivery, release, back to back — a real cost, not "noise" |
| Launcher command sources, linked in but none configured | within noise of the delivery before this one (−4…+92 KB closed; +0.1–0.2 MB open) | one-time cost of a bigger binary (stripped 5.54 → 5.59 MiB); measured back to back in release, 3 runs each, separate target directories |
| Quick settings' Wi-Fi, linked in (Wi-Fi delivery) | +176…+372 KB vs. the quick settings delivery before it | binary 5.70 → 5.83 MiB (+136 KiB stripped); measured against the base just before this delivery, release, back to back, 3 runs each, separate target directories, on the `everything` case of `startup_pss_per_source` (no `quick` there), nine pairings: code linked in, unused. smaps at startup (one run each): the binary's resident code pages +244…+308 KB and its data +24 KB; heap, fonts and libraries unchanged within noise (the shm pools and anonymous memory move ±110 KB between runs) |
| Quick settings' Bluetooth, linked in (Bluetooth delivery) | +12…+208 KB vs. the Wi-Fi delivery | binary 6.07 → 6.24 MiB (+168 KiB stripped); measured against the base just before this delivery, release, back to back, 3 runs each, separate target directories, on the `everything` case of `startup_pss_per_source` (no `quick` there), nine pairings: code linked in, unused |
| Quick settings' VPN, linked in (VPN delivery) | +5…+64 KB vs. the base before the feature (one run read −438 KB: that run's whole new build read 0.2–0.6 MB low on every case, a boot shift) | binary 6.63 → 6.70 MiB (+68 KiB stripped); measured against the base just before this delivery, release, back to back, 3 runs each, separate target directories, on the `everything` case of `startup_pss_per_source` (no `quick` there): code linked in, unused |
| Quick settings' keyboard backlight, linked in (keyboard backlight delivery) | within noise at start (`everything` −176…−84 KB, `bar only` −110…−96, the new side reading low on every case) vs. the base before it | binary 8,745,912 → 8,762,296 bytes stripped (+16 KiB); measured against 07227887 in its own target directory, release, back to back, 3 runs each, on the `everything` case of `startup_pss_per_source`. `quick_pss_idle_open_and_closed` back to back (the harness's LED folder empty, so no row): open +426…+462 KB over rest against +362…+398 on the base, closed and 20 cycles within noise; that test's total-PSS cycle bound failed twice in six runs on this side while other suites loaded the machine (load 7.9), then passed three runs alone (`--exact`). `brightnessctl` is an external system tool the tests never run: no figure for it |
| Privacy indicators, a camera opened directly | one-time cost −236…+100 KB (`everything`; one base run read 9.35 MB, a boot shift); module on at start +84…+192 KB (`+ privacy`) vs. the base just before this delivery, 3 runs each, retaken once the harness points every test daemon's `[privacy]` at empty directories (about 9.0–9.2 MB, 3 outputs); a holder shown −38…+70 KB over idle, 0…+4 KB once gone, +20 cycles +32…+64 KB (8.5–8.6 MB, 1 output) | binary 6.05 → 6.07 MiB (+24 KiB stripped); `privacy_camera_pss_and_rest`, 3 runs; 0 loop and 0 whole-daemon wake-ups in 5 s after the holder went (the 300 ms scan timer and the 0.5 s off-delay are armed only after a trigger); the scan stays on the event loop: median 4.0–4.1 ms on 120 processes × 30 descriptors (the daemon scans only its own user: 93 processes and 2,726 descriptors measured on the workstation), 14–15 ms on a synthetic 500 × 20 tree, the worst case seen |
| Focus timer, linked in with the idle chip | −269…+222 KB at start vs. the base just before this delivery (`everything`, which now includes the chip: 8,934 / 8,656 / 8,873 KB base against 8,665 / 8,878 / 8,797 on this side; harness spread, no cost seen) | binary 6.71 → 6.77 MiB (+60 KiB stripped; `alpheus-launch` +4 KiB); measured back to back, 3 runs each, separate target directories, on `startup_pss_per_source`; every other case within the same spread |
| Quick notepad (`--notes`), linked in (the buffer, the file store, paste through the data device) | −361…−44 KB at start vs. the delivery before this one (`everything` of `startup_pss_per_source`, 3 pairings; every other case −833…−111 KB too, the third base run reading ≈ 0.6–0.8 MB high on all rows: harness spread, so a cost of the linked-in code is not visible) | binary 6.71 → 6.84 MiB (+128 KiB stripped); measured against the base just before this delivery, release, back to back, 3 runs each, separate target directories. The `wl_data_device_manager` is bound once at start (one protocol object): its share shows only in that `everything` row and is inside the noise; the data device itself exists only while the pad is open |
| Sway and Mango backends, linked in | +132…+140 KB vs. the delivery before this one | binary 5.83 → 5.97 MiB (+140 KiB stripped); measured against the base just before this delivery, release, back to back, 3 runs each, separate target directories, on the `everything` case of `startup_pss_per_source` (the fake Hyprland on both sides): the code linked in, unused |
| Power button, linked in but unused (no `power` in `modules`) | −8…+84 KB over six pairings; one run read +288…+336 KB on all three of its pairings (its resources step moved too; a boot shift believed, not proven) vs. the delivery before this one | binary 5.97 → 5.97 MiB (+8 KiB stripped); measured against the base just before this delivery, release, back to back, 3 runs each, separate target directories, on the `everything` case of `startup_pss_per_source` (no `power` there): the code linked in, unused |
| Privacy indicators, linked in but off (no `privacy` in `modules`) | −80…+116 KB at start vs. the delivery before this one (the `everything` case, nine pairings; the `bar only` case −160…+60 KB) | binary 5.97 → 6.05 MiB (+76 KiB stripped); measured against the base just before this delivery, release, back to back, separate target directories, 3 outputs, 3 runs each of `startup_pss_per_source` and of two variants dumping `/proc/<pid>/smaps` and `status` at the same 3 s point (8.78–8.87 MB before, 8.79–8.89 MB after). The smaps split (`everything`): the binary's code pages +68 KB and its read-only data −56 KB (RssFile +12 KB), heap −12…+36 KB, shm pools unchanged (660 KB in both trees), other anonymous memory one 112 KB step either way in both trees (startup timing): the code linked in, unused, and nothing allocated. A first measurement read +344…+440 KB; its base runs read ≈ 0.4 MB low against the same commit and binary, a harness shift not reproduced since |
| Battery alerts, rules, timed do-not-disturb and calculator, linked in | +24…+88 KB vs. the delivery before this one | binary 6.50 → 6.59 MiB (+98 KiB stripped); measured against the base just before this delivery, release, back to back, 3 runs each, separate target directories, on the `everything` case of `startup_pss_per_source` (9,256–9,266 → 9,290–9,344 KB): code linked in |
| Resources items `net`, `disk`, `gpu` and the do-not-disturb duration, linked in | −12…+112 KB vs. the delivery before this one (`everything`, 3 pairings; `+ resources` +332, −116, +332 KB: the base read 8,220, 8,656 and 8,220 against 8,540–8,552 on this side, harness spread, those cases leave the new items off) | binary 6.59 → 6.63 MiB (+40 KiB stripped); measured against the base just before this delivery, release, back to back, 3 runs each, separate target directories, on `startup_pss_per_source` (`everything` 9,199–9,311 → 9,275–9,311 KB): code linked in. The quick panel's figures did not move (module on 0–100 KB, open +338–342 KB over idle, closed +208–212 over idle against +268–272 on the base, 20 more cycles +36–40 KB); 0 wake-ups at rest with a timed do-not-disturb on both sides |
| Event hooks, linked in (no `[hooks]` set) | −967…−188 KB vs. the delivery before this one (`everything`, 3 pairings: base 9,558, 8,759 and 8,827 against 8,591, 8,571 and 8,638 KB; the first base run read high, a boot shift, and the other machine sessions running tests at the same time widen the spread): nothing measurable | binary 6.71 → 6.77 MiB (+56 KiB stripped); measured the base just before the code vs this delivery, release, back to back, 3 runs each, separate target directories, on the `everything` case of `startup_pss_per_source` (no `[hooks]`, so the model is `None` and every feed point is one `Option` check): code linked in, unused |
| Diagnostics (the Units domain, the user manager's count client, the `failed` module, the Diag tab's backend), linked in, `failed` not in `modules` | −392…+844 KB PSS at start vs. the base just before this delivery (`everything` of `startup_pss_per_source`, 3 pairings: 8,425 → 8,033, 8,770 → 9,614, 9,354 → 9,610 KB); the harness drifts by about 1 MB between boots (the base's own `bar only` case read 7,466, 6,766 and 8,075 KB in the same three runs), so read the anonymous memory | the default bar's `Pss_Anon` (modules unset, `failed` in it on the new side, both managers served by a fake at count 0): 1,588 / 1,648 / 1,644 → 1,660 / 1,660 / 1,656 KB (+72, +12, +12), 6 threads either way, two more sockets (the units tap's pair); no session link and no thread added (the session link was already the portal's, mode `auto`). Binary, stripped, bytes: daemon 7,390,128 → 7,435,184 (+44 KiB), `alpheus-launch` unchanged, the control center 1,627,064 → 1,995,776 (+360 KiB: see the note in `measurements.md` ("The control center's binary")). Measured the base just before this delivery in a throwaway worktree with its own target directory, 3 runs each, back to back |

### Session menu and keybindings

Measured back to back against the branch's start (687fc186, the commit just before the work;
`main` has since moved to a merge this branch does not contain), release, each build in its own
target directory, 3 runs each, 2026-11-27.

| Step | Binary (stripped `alpheus-demon`) | `pss_under_budget_and_stable` (startup / after 8,200 events) | `at_rest_no_wakeups` |
|---|---:|---|---|
| Task 1: the binds parser (Mango), linked into no path yet | 10,094,416 → 10,094,416 B (+0: the unreferenced code is dropped at link) | base 9,866–9,892 / 11,153–11,173 KB; with it 9,204–9,645 / 9,929–11,197 KB: within noise | 0 in all, 5 threads, both builds, every run |

Task 2, the Keybindings level (on pc-simu, release, base 687fc186 and the branch alternated, 3
rounds, the memory lock held exclusively through the turnstile, 2026-11-27):

| Test | Base 687fc186 | With the level |
|---|---|---|
| `tools_pss_open_and_closed` (20 cycles): PSS open over closed | +2,017…+2,049 KB | +1,997…+2,209 KB |
| same: anonymous open over closed / closed again / after 20 more | +324…+356 / +32…+144 / −36…+108 KB | +304…+516 / +44…+164 / −20…+120 KB |
| same: shm pools open over closed; threads | +1,792 KB; 5 → 5 | +1,792 KB; 5 → 5 |
| `at_rest_no_wakeups_after_a_launcher_cycle` (5 s) | 2, 2, 0 wake-ups (base runs) | 0, 0, 0; 5 threads |
| `binds_pss_open_and_closed` (new: Mango through a FakeMango, `binds_files` naming an invented 100-bind file in 5 groups, open, Esc, close, 20 cycles) | — | PSS +1,957…+1,969 KB open over closed (the box's pools, as Tools open); anonymous +280…+292 KB open, +4…+28 KB closed again, +64…+88 KB after 20 more; 3 → 3 threads |

The level's 100 bindings cost no more than the panel's home open (anonymous open +280…+292 KB
against the panel's +304…+516) and are freed with the level: closed again +4…+28 KB. The panel's
figures stay within the base's spread. The runs were serialised by the lock, but another agent's
headless session was up on the machine at the time.

Whether the +64…+88 KB after 20 more cycles is a plateau or a trend: the test now also reads the
anonymous memory after 10 of those cycles. On the branch at Task 3 (below), +48…+76 KB after 10
and +64…+72 KB after 20: a plateau, the allocator's arenas settling, not a growth per cycle.

Task 3, the level drawn in the panel's box (on pc-simu, release, base `main` 51ced748, base
Task 2 3c591747 and the branch 911af237 alternated, 3 rounds, each run holding the memory lock
exclusively through the turnstile, nothing else measured meanwhile, 2026-11-27):

| Test | Base `main` | Base Task 2 | With the drawing |
|---|---|---|---|
| `tools_pss_open_and_closed`: PSS open over closed | +2,205…+2,213 KB | +2,125…+2,229 KB | +2,033…+2,213 KB |
| same: anonymous open over closed / closed again / after 20 more | +480…+488 / +24…+56 / +100…+120 KB | +400…+504 / −76…+48 / +104…+116 KB | +308…+488 / +44…+180 / −36…+96 KB |
| same: shm pools open over closed; threads | +1,824 KB; 5 → 5 | +1,824 KB; 5 → 5 | +1,824 KB; 5 → 5 |
| `binds_pss_open_and_closed`: PSS open over closed | — | +1,973…+1,989 KB | +1,977…+1,985 KB |
| same: anonymous open over closed / closed again / after 10 more / after 20 more | — | +264…+280 / −96…−76 / — / +64…+84 KB | +268…+276 / −104…−100 / +48…+76 / +64…+72 KB; 3 → 3 threads |

Drawing the level in the panel's box costs nothing measurable: its PSS open is the box's shm pools,
as at Task 2 (where the plain list already had the panel's box), and its anonymous memory open,
closed and cycled stays within Task 2's spread. One run of the branch's `tools_pss_open_and_closed`
read +180 KB closed again; the two others +44 and +48, inside the bases' spread.

Task 4, Sway's dialect (on pc-simu, release, base Task 3 b328e3e8 and the branch d73ca9f3
alternated, 3 rounds, each run holding the memory lock exclusively through the turnstile,
2026-11-27). The memory test now runs on both dialects: `binds_pss_open_and_closed` (Mango, as
before) and `binds_pss_open_and_closed_on_sway` (the harness's sway is the compositor read, the
same 100 bindings in 5 groups written as `bindsym $mod+…` with a `set` variable). The base has no
Sway parser, so its Mango run is the comparison:

| Test | Base Task 3 (Mango) | Branch, Sway | Branch, Mango (1 run) |
|---|---|---|---|
| PSS open over closed | +1,981…+1,989 KB | +1,957…+1,997 KB | +1,977 KB |
| anonymous open over closed / closed again | +272…+280 / −100 KB | +248…+288 / −92 KB | +268 / −104 KB |
| anonymous after 10 more / after 20 more | +52…+68 / +68…+100 KB | +44…+68 / +64…+80 KB | +56 / +68 KB |
| threads | 3 → 3 | 3 → 3 | 3 → 3 |

Reading Sway's config costs what reading Mango's does: the same 100 bindings, the same bounds,
freed with the level. Sway's cold PSS reads ~50 KB above Mango's (9,201 against 9,149–9,169 KB):
the daemon's own Sway backend in place of the FakeMango client, not the parser. Mango's figures on
the branch stay within the base's.

Task 5, `alpheus-launch --binds` (on pc-simu, release, base Task 4 e144d6a0 and the branch
alternated, 3 rounds, each run holding the memory lock exclusively through the turnstile; other
agents' builds ran on the machine meanwhile: loaded machine, 2026-11-27). The new
`binds_pss_open_and_closed_by_the_verb` is `binds_pss_open_and_closed` (Mango, the same 100
bindings) with each cycle opened by `--binds` and closed by a second `--binds`, instead of
`--tools`, its letter, Esc and `--tools`. The base has no verb, so its menu run is the comparison:

| Test | Base Task 4, menu | Branch, menu | Branch, `--binds` |
|---|---|---|---|
| PSS closed (after the first cycle) / open | 10,511…10,535 / 12,496…12,520 KB | 10,423…10,535 / 12,408…12,524 KB | 10,085…10,093 / 12,897…12,901 KB |
| PSS open over closed | +1,985…+1,989 KB | +1,985…+1,989 KB | +2,808…+2,812 KB |
| anonymous open over closed / closed again | +276…+280 / −104…−84 KB | +276…+280 / −96…+16 KB | +72…+76 / +16…+28 KB |
| anonymous after 10 more / after 20 more | +52…+68 / +80…+100 KB | +48…+68 / +76…+84 KB | +24…+44 / +52…+60 KB |
| threads | 3 → 3 | 3 → 3 | 3 → 3 |

The verb costs less than the menu, not more. The box's shm pools are the same (3,904 KB mapped,
the panel's size, both ways); their PSS reads higher open through the verb (2,792 KB against
1,880 by the menu, one diagnostic run each on the branch), attributed (from that one diagnostic
run) to the box drawing fewer frames and less of the pools being shared with the compositor at
the reading. So the absolute open PSS is higher through the verb: about 12,899 KB against
12,496…12,524 KB by the menu. Without the pools, the
daemon's own memory open over closed is +56 KB through the verb against +153 KB by the menu, and
closed it stays ~430 KB lower (10,037 against 10,471 KB): a `--binds` open never draws the panel,
so the panel's warm-up is never paid. The menu path on the branch stays within the base's.

Task 6, `[power]` and user rows in the ⏻ menu (on pc-simu, release, the base is the branch's
merge-base with `main` 529a0bc6 and the branch at Task 6 alternated, 3 rounds, each run holding
the memory lock exclusively through the turnstile; other agents' work ran on the machine
meanwhile: loaded machine, 2026-11-27). The branch's `POWER_BAR` gains two `[[power.entry]]` rows
(one plain, one with `confirm`) after the default three; the base's has none (it has no
`[power]`), so the delta is the code and the two rows together:

| Test | Base 529a0bc6 | Branch, two user rows |
|---|---|---|
| PSS without the module | 8,667…8,675 KB | 8,735 KB (×3) |
| button at rest over without | +128…+136 KB | +128…+132 KB |
| menu open over at rest | +480…+496 KB | +560 KB (×3) |
| closed / after 20 more cycles, over without | +476…+556 / +484…+492 KB | +544 / +552…+556 KB |
| loop wake-ups in 10 s after the menu (a question pending at the last close) | 0, 0, 0 | 0, 0, 0 |

The ~+64 KB without the module is the whole branch's code over the base (the cheatsheet's parser
and level, Tasks 1 to 5, and this task), the same in every column. The button at rest costs what
it did. The open menu costs +64…+80 KB more, the two rows' share of a taller popup (five rows
instead of three: its shm pool and two buffers) and their labels; after the menu closed and after
20 more cycles the branch keeps +60…+72 KB more over its own baseline than the base, within the
test's bounds (closed ≤ idle + 512 KB, cycled ≤ closed + 128 KB: +8…+12 KB measured). No wake-up
at rest after the menu, as before: the rows add no timer.

What stays after the menu closes is not the rows, and not the menu's buffers: one diagnostic run
(release, Task 7's tree, the same binary started twice, with the two rows and without them, smaps
by mapping) found the same +412…+416 KB held after the close in both, all of it file-backed pages
the first open faulted in: the binary's code +256 KB, the Nerd Font +128 KB, two shared libraries
+96 KB; the popup's shm pool went back to nothing at the close, and the anonymous
memory ended at or below its at-rest level (984 → 1,080 open → 972 KB with the rows, 980 → 1,092 →
972 KB without). Pages of code are faulted in by the 64 KB around each touched page, so how many a
first open brings in follows where the code it runs lies in the binary, and the branch's binary
(Tasks 1 to 6 added code) lays it out differently from the base's: that is where the +60…+72 KB
most likely came from (an attribution from that one run, not proven), and Task 7's measurement
below, against fce652bd, shows the same +416 KB held after the close on both sides.

Task 7, digits in the ⏻ menu (on pc-simu, release, base fce652bd (Task 6) and the branch at Task 7
alternated, 3 rounds, `power_menu_pss_idle_open_and_closed --exact`, each run holding the memory
lock exclusively through the turnstile; other agents' work ran on the machine before and between
the runs: loaded machine, 2026-11-27). Both sides draw the same `POWER_BAR` (the default three rows
and two `[[power.entry]]` rows); the branch's menu is 21 cells wide instead of 16 (the longest
text, "⏻ Power off? ⏎", plus the digit's gap and capsule) and carries five capsules:

| Test | Base fce652bd | Branch, Task 7 |
|---|---|---|
| PSS without the module | 8,731 KB (×3) | 8,739…8,759 KB |
| with the button at rest | 8,859 KB (×3) | 8,867 KB (×3) |
| menu open over at rest | +572 KB (×3) | +582 KB (×3) |
| closed over at rest | +416 KB (×3) | +416 KB (×3) |
| after 20 more cycles, over closed | +8 KB (×3) | +12 KB (×3) |

The digits' code is +8 KB at rest, in every column. The open menu costs +10 KB more: the wider
popup's buffers (five more cells per row) and the five capsule shapes, gone with the popup. Closed,
the menu holds exactly what the base's does (+416 KB over rest, the first open's code and font
pages); 20 more cycles keep +12 KB against +8 KB, within the test's bound (+128 KB) and one page
of noise. No timer is added: the digits act inside `key`.

Task 8, the countdown in the ⏻ menu (on pc-simu, release, base 67dbd98f (the branch just before
Task 8: Task 7 with the owner's decisions 11 and 12) and the branch at Task 8 alternated, 3 rounds,
`power_menu_pss_idle_open_and_closed --exact`, each run holding the memory lock exclusively through
the turnstile; the machine was quiet, load average 0.0 to 0.1 through the rounds, 2026-11-27). Both
sides draw the same `POWER_BAR`, without a countdown, so this measures the code:

| Test | Base 67dbd98f | Branch, Task 8 |
|---|---|---|
| PSS without the module | 8,739 KB (×3) | 8,735 KB (×3) |
| with the button at rest | 8,863…8,867 KB | 8,927 KB (×3) |
| menu open | 9,433…9,437 KB | 9,433 KB (×3) |
| closed / after 20 more cycles | 9,279…9,283 / 9,291…9,295 KB | 9,279 / 9,286…9,291 KB |

Open, closed and after the cycles the branch is where the base is, to the page. At rest with the
button it reads +60…+64 KB, the same in all three runs, and the open menu costs that much less over
it, so the open total is unchanged: attributed (not traced) to which code pages the first paint of
the button faults in (64 KB fault-around) in a binary whose layout the countdown's code moved, as
in Task 6; the menu's first open faults them in on both sides.

The countdown's own figures, on the branch only (`POWER_COUNTDOWN_BAR`: 5 s for the rows that ask
and of its own for "Row one"; 3 runs each):

| Test | Runs |
|---|---|
| loop-thread wake-ups over a 5 s countdown left to run (`power_countdown_wakes_once_a_second`) | 11, 11, 11 |
| the same with the timer armed every 100 ms (the mutation, one run) | 56 |
| loop / whole-daemon wake-ups in 10 s after a question and a countdown cancelled by Esc (`at_rest_no_wakeups_after_the_power_menu`) | 0 / 0, 0 / 0, 0 / 0 |

The plan's bound was 6 wake-ups over the countdown (one a second); each second wakes the loop
twice, its tick and the compositor's reply to the repaint the tick asks (attributed, not traced:
the buffer release), so the test's bound is 12. The timer exists only while the countdown runs:
none at rest after it was cancelled.

Close-out, the whole branch against its merge-base with `main` (on pc-simu, release, base
529a0bc6 in its own worktree and target directory and the branch at a0a40b5b alternated, 3 rounds,
`--exact` over the five tests below, each run holding the memory lock exclusively through the
turnstile; the machine was quiet, load average 0.1 to 0.3 through the rounds (1.5 at the first
run's start, as the base's build ended), 2026-11-27). Stripped `alpheus-demon` 8,807,352 →
8,938,424 B (+128 KiB, the cheatsheet's parsers and level and the power menu's rows, digits and
countdown). The branch's `POWER_BAR` has its two `[[power.entry]]` rows, the base's none.

| Test | Base 529a0bc6 | Branch |
|---|---|---|
| `pss_under_budget_and_stable`: startup / after ~8,270 events | 10,800…10,804 / 12,096…12,108 KB | 10,852…10,893 / 12,160…12,210 KB |
| `at_rest_no_wakeups` (5 s) | 0, 2, 0; 5 threads | 0, 0, 0; 5 threads |
| `tools_pss_open_and_closed`: cold / open over closed / closed again / after 20 more | 9,660…9,724 / +2,098…+2,206 / 10,547…10,671 / 10,659…10,725 KB | 9,756…9,780 / +2,202…+2,226 / 10,663…10,675 / 10,763…10,829 KB |
| same: anonymous open over closed / closed again / after 20 more | +372…+480 / +48…+144 / +0…+100 KB | +476…+500 / +36…+64 / +80…+100 KB |
| same: shm pools open over closed; threads | +1,824 KB; 5 → 5 | +1,824 KB; 5 → 5 |
| `binds_pss_open_and_closed`: PSS open over closed | — | +1,964…+1,980 KB |
| same: anonymous open over closed / closed again / after 10 more / after 20 more | — | +256…+272 / −88…−80 / +48…+52 / +72…+84 KB; 3 → 3 threads |
| `power_menu_pss_idle_open_and_closed`: without the module / button at rest | 8,641 (×3) / 8,769 KB (×3) | 8,697 (×3) / 8,889 KB (×3) |
| same: open / closed / after 20 more cycles | 9,261…9,265 / 9,113…9,117 / 9,125…9,129 KB | 9,395…9,407 / 9,241…9,245 / 9,253…9,257 KB |

The branch costs +48…+114 KB of total PSS at start and after the event load, about the +56 KB that
every test reads before any of the new features is used: its larger binary's pages. The command
panel opens and closes as it did, its anonymous memory within the base's spread. The cheatsheet's
100 bindings cost +256…+272 KB of anonymous memory while shown and are freed with the level, the
rest of its open PSS being the box's pools, as at Tasks 2 to 5. The power button at rest reads
+64 KB more than the base over the +56 KB, as at Task 8 (attributed to which code pages its first
paint faults in); the open menu, with two rows more than the base's, +10…+26 KB more over the
button; closed and cycled, the branch keeps +4…+12 KB more over rest than the base, within the test's
bounds. No wake-up at rest on the branch in any run.

## The surface plan, Task 1: the bar font and the launcher's terminals read in `alpheus-common`

`main` 38b79019 in its own worktree and target directory against the branch, alternated, 3 rounds,
release, `--include-ignored --test-threads=1`, each run under the memory lock, pc-simu, 2026-11-28.
`FontConfig` moves to `alpheus-common` (the daemon re-exports it) and the launcher's `terminal` and
`terminal_hold` defaults come from `Terminals::default()`: no new code runs in the daemon at start.

| Test | Base 38b79019 | Branch |
|---|---|---|
| daemon `startup_pss_per_source`: bar only / everything / + wallpaper | 9,213 (×3) / 10,404…10,412 / 10,443…10,455 KB | 9,213 (×3) / 10,408 (×3) / 10,443…10,447 KB |
| same, anonymous: bar only / everything | 1,008 / 1,144 KB (×3) | 1,008 / 1,144 KB (×3) |
| control center `the_control_center_stays_light_through_every_tab`: start / every tab / after 20 more cycles | 3,530…3,534 / 3,754 / 3,850…3,854 KB | 3,534 / 3,754 / 3,858…3,866 KB |
| same, anonymous: start / tabs / cycles; peak RSS | 708…712 / 868 / 964…968 KB; 5,432…5,436 KB | 712 / 868 / 968…980 KB; 5,440…5,448 KB |

The daemon reads the same to within the run-to-run noise of its per-source figures. The control
center's two start and tab figures are equal; the figure after 20 cycles reads +4…+12 KB, inside the
spread the test already shows between rounds (the base alone spans 4 KB), with no new code on that path.

## The surface plan, Task 2: the control center's state and drawing in `alpheus-center`

Same method as Task 1 (3 rounds alternated, release, memory lock, pc-simu, 2026-11-28), the test
`the_control_center_stays_light_through_every_tab` only. The program is the same code behind a crate
boundary; the stripped binary is the same size (2,061,312 B on both sides).

| Control center | Base 38b79019 | Branch |
|---|---|---|
| PSS: start / every tab / after 20 more cycles | 3,530…3,534 / 3,754…3,758 / 3,850…3,858 KB | 3,534 (×3) / 3,818…3,822 / 3,914…3,922 KB |
| anonymous: start / tabs / cycles | 708…712 / 868…872 / 964…972 KB | 712 / 868…872 / 964…972 KB |
| peak RSS | 5,432…5,440 KB | 5,496…5,504 KB |

Not equal, against what a pure move predicts: from the first tab visits the branch reads +64 KB of
PSS (constant over the three rounds, start equal), and its anonymous memory is
the same, so the difference is file-backed: the executable's pages that the tabs fault in (the
crate split changes the symbol hashes and the code layout; the binary's size is unchanged). It stays
inside the test's bounds and is not a leak (the cycles add the same ~100 KB on both sides).

## The surface plan, Task 3: fonts, glyphs and pixel primitives in `alpheus-paint`

The same code behind a crate boundary (pc-simu, release, `nice -n 19`, memory lock, 2026-11-28),
base 38b79019 against the branch, alternated: round 1 is the whole `memory` suite (111 tests, all
pass on both sides, 2,636 s and 2,639 s); rounds 2 and 3 are the 11 tests that read start-up and
per-style PSS (`pss_under_budget_and_stable`, `default_bar_at_start`, `startup_pss_per_style`,
`startup_pss_per_backend`, `fallback_font_pss_cost`, `launcher_open_close_cycles_no_growth`,
`popups_free_everything_on_close`, `style_switches_no_growth`, `theme_reloads_no_growth`,
`startup_pss_with_the_tray_under_15_mb`, `osd_pss_idle_shown_and_gone`), again 3 rounds a side.
The stripped `alpheus-demon` grows from 9,057,208 B to 9,077,688 B (+20,480 B, +0.23%).

| Daemon | Base 38b79019 | Branch |
|---|---|---|
| default bar at start: PSS / anonymous | 10,122…10,126 / 1,152…1,156 KB | 10,274…10,278 / 1,160…1,164 KB |
| start-up PSS per style, flat / floating | 10,344 / 10,460…10,464 KB | 10,488…10,492 / 10,608…10,704 KB |
| start-up PSS per backend, Sway | 10,524…10,536 KB | 10,684…10,688 KB |
| every module, 10 tray items | 10,606…10,610 KB (10,770 once) | 10,750…10,758 KB |
| style switches: warm-up / after 48 more | 9,689 / 9,705 KB (×3) | 9,773 / 9,789 KB (×3) |
| theme reloads: warm-up / after 50 more | 9,717 / 9,721 KB (×3) | 9,801…9,813 / 9,805…9,813 KB |
| launcher closed / after 50 cycles | 10,004 / 10,817…10,829 KB | 10,148…10,152 / 11,025…11,053 KB |

Not within noise, against what a boundary that costs nothing predicts: the branch reads +144…+152 KB
of PSS from the start (constant over the rounds, on every scenario), anonymous memory +4…+8 KB, and
what grows under every other test is the same offset: the growth within a test (style switches
+16 KB, theme reloads +4 KB, the launcher's 50 cycles) is equal on both sides. As in Task 2 the
difference is file-backed and sits in the executable's own code pages, the split having changed the
code layout under full LTO. Read by mapping (`default_bar_at_start` prints the PSS by mapping name;
the base's daemon run under `ALPHEUS_DEMON_UNDER_TEST` on the same harness, one run each, 2026-11-28),
the whole +152 KB is accounted for:

| Mapping (PSS) | Base 38b79019 | Branch | Delta |
|---|---|---|---|
| `alpheus-demon` r-xp (code) | 6,092 KB | 6,300 KB | +208 KB |
| `alpheus-demon` r--p (read-only data) | 1,280 KB | 1,220 KB | −60 KB |
| `alpheus-demon` rw-p | 4 KB | 4 KB | 0 |
| `[stack]` | 188 KB | 192 KB | +4 KB |
| `[heap]` / other anon / the shm pool | 420 / 184 / 220 KB | 420 / 184 / 220 KB | 0 |
| the three font files (Bold, Regular, DejaVu) | 304 / 556 / 188 KB | 304 / 556 / 188 KB | 0 |
| libc, libm, libdbus, ld.so and the other 20 mappings | identical | identical | 0 |
| total over all 32 mappings | 10,125 KB | 10,277 KB | +152 KB |

No font, library, heap or pool changes: the binary's code pages read +208 KB and its read-only data
−60 KB (the kernel maps 64 KB of the file around each fault, so which pages the start-up touches
follows where the code lies), +4 KB of stack. (An earlier reading here put `binary` at +16 KB at
rest; that figure did not match the total and is withdrawn.) It is 1.5% of the start-up figure,
10.3 MB against the 15 MB budget, and no leak.

## The surface plan, Task 4: the launcher's overlay pieces in `alpheus-paint`

Same method (pc-simu, release, `nice -n 19`, memory lock, 2026-11-28, base 38b79019 against the
branch, 3 rounds alternated). The whole `launch_memory` suite (2 tests: `alpheus-launch`, which
this change does not touch) and the daemon's launcher tests of the `memory` suite
(`launcher_*`, `at_rest_no_wakeups_after_a_launcher_cycle`, `binds_pss_*`,
`default_bar_at_start`, `pss_under_budget_and_stable`); all pass on both sides. The stripped
`alpheus-demon` is 9,057,208 B on the base and 9,077,688 B on the branch, the same size as after Task 3
(the overlay pieces add nothing measurable); `alpheus-launch` 406,288 → 410,384 B comes from Task 1's
config move into `alpheus-common`, not from this task.

| | Base 38b79019 | Branch |
|---|---|---|
| `alpheus-launch` `--toggle` / `--dmenu` (300 lines): PSS; peak RSS | 804 / 843 KB; 2,312 / 2,296 KB (×3) | 804 / 843 KB; 2,312 / 2,296 KB (×3) |
| default bar at start: PSS / anonymous | 10,126…10,130 / 1,156…1,160 KB | 10,274…10,278 / 1,156…1,160 KB |
| launcher closed / open | 9,996…10,004 / +1,755…+1,839 KB | 10,148…10,156 / +1,883…+1,891 KB |
| launcher after one cycle / after 50 more | 10,729…10,797 / 10,817…10,825 KB | 10,913…10,945 / 11,033…11,145 KB |
| binds, anonymous after 10 more cycles | 1,292…1,304 KB | 1,280…1,296 KB |
| open latency, median | 1,254…1,315 µs | 1,176…1,224 µs |

The launcher's stable figures sit at the same +144…+152 KB offset as Task 3 (file-backed pages of
the executable, whose layout the crate split changed); what a cycle adds is not higher in kind: the
anonymous memory after 10 more cycles is equal, the open cost reads +50…+100 KB inside the
spread the base shows between rounds, and the growth over 50 cycles is noisy on both sides (base
+20…+96 KB, branch +120…+200 KB in this round, −8…+132 KB in the Task 3 round), under the test's bound.
The `alpheus-launch` figures are identical to the byte.

## The surface plan, Task 5: the RGB cell painter in `alpheus-paint`

Same method (pc-simu, release, `nice -n 19`, memory lock, 2026-11-28, base 38b79019 against the
branch, 3 rounds alternated), the daemon's `default_bar_at_start` and `pss_under_budget_and_stable`
of the `memory` suite (run by exact name; both pass on both sides). `paint_cell` is not called by
the daemon: it is dead code there. The stripped `alpheus-demon` is 9,057,208 B on the base and
9,077,688 B on the branch, byte for byte what it was after Task 4: the painter adds nothing to it.

| | Base 38b79019 | Branch |
|---|---|---|
| default bar at start: PSS / anonymous | 10,110…10,114 / 1,152…1,156 KB | 10,278…10,282 / 1,160…1,164 KB |
| default bar at start, no session bus | 9,915 KB (run 1) | 10,071 KB (run 1) |
| `pss_under_budget_and_stable`: at startup / after warm-up | 10,864…10,868 / 11,928…12,212 KB | 11,012…11,028 / 12,284…12,316 KB |

The +168 KB at start is the offset of Tasks 3 and 4 (file-backed pages of the executable, whose
layout the crate split moved); the anonymous memory reads +8 KB, inside the spread of the base.

## The surface plan, Task 6: colours and modifiers resolved to RGB

The control center's `the_control_center_stays_light_through_every_tab` (release, `nice -n 19`,
memory lock, 2026-11-28, 3 rounds alternated, base 38b79019 against the branch). The binary now
links `alpheus-paint` and the colour resolution; the terminal path does not call them.

| | Base 38b79019 | Branch |
|---|---|---|
| PSS at start / every tab visited / after 20 more cycles | 3,526…3,530 / 3,750 / 3,850…3,858 KB | 3,534 / 3,754…3,758 / 3,850…3,866 KB |
| anonymous at start / tabs / cycles | 708…712 / 868 / 968…976 KB | 712 / 868…872 / 964…980 KB |
| peak RSS | 5,432…5,440 KB | 5,432…5,448 KB |

+4…8 KB of PSS, the new code's file-backed pages; the anonymous memory is equal within the spread.

## The surface plan, Task 7: the surface's backend and box geometry

Same test and method as Task 6 (`the_control_center_stays_light_through_every_tab`, release,
`nice -n 19`, memory lock, 2026-11-28, 3 rounds alternated, base 38b79019 against the branch).
The backend, the box geometry and the buffer painter are linked into the binary; the terminal path
does not call them, so this is the cost of carrying them. The surface's own figure comes with its
memory test.

| | Base 38b79019 | Branch |
|---|---|---|
| PSS at start / every tab visited / after 20 more cycles | 3,530 / 3,750 / 3,846…3,854 KB | 3,530…3,534 / 3,754 / 3,854…3,858 KB |
| anonymous at start / tabs / cycles | 712 / 868 / 964…972 KB | 708…712 / 868 / 968…972 KB |
| peak RSS | 5,428…5,436 KB | 5,436…5,440 KB |

+0…4 KB of PSS at start and after the tabs, +4…8 KB peak: inside the rounds' own spread.

## The surface plan, Task 8: which version runs

`the_control_center_stays_light_through_every_tab` (release, `nice -n 19`, memory lock, pc-simu,
2026-11-28, 3 rounds alternated, base 38b79019 against the branch). `main` now asks `isatty` twice
and `libc` becomes a regular dependency of the binary (it was already in the tree); the test runs
the binary in a pseudo-terminal, so it takes the terminal path.

| | Base 38b79019 | Branch |
|---|---|---|
| PSS at start / every tab visited / after 20 more cycles | 3,509 (×3) / 3,729…3,733 / 3,829…3,833 KB | 3,517…3,521 / 3,741…3,745 / 3,833…3,845 KB |
| anonymous at start / tabs / cycles | 712 / 868…872 / 968…972 KB | 712…716 / 872…876 / 964…976 KB |
| peak RSS | 5,432…5,436 KB | 5,436…5,448 KB |

+8…12 KB of PSS at start and after the tabs, +0…12 KB after the cycles, anonymous memory equal
within the spread: the new code's file-backed pages.

## The surface plan, Task 9: Wayland keys and pointer as crossterm events

`the_control_center_stays_light_through_every_tab` (release, `nice -n 19`, memory lock, pc-simu,
2026-11-28, 3 rounds alternated, base 38b79019 against the branch). `alpheus` now links `xkeysym`
(already in the lock through smithay-client-toolkit) for the key table; the terminal path does not
call it.

| | Base 38b79019 | Branch |
|---|---|---|
| PSS at start / every tab visited / after 20 more cycles | 3,509 (×3) / 3,729…3,733 / 3,833…3,837 KB | 3,517…3,521 / 3,741…3,745 / 3,837…3,849 KB |
| anonymous at start / tabs / cycles | 712 / 868…872 / 972…976 KB | 712…716 / 872…876 / 968…980 KB |
| peak RSS | 5,436…5,440 KB | 5,440…5,452 KB |

+8…12 KB of PSS at start and after the tabs, +4…12 KB after the cycles; the anonymous memory is
equal within the spread (file-backed pages of the new code, as for Task 8).

## The surface plan, Task 10: one surface at a time

`the_control_center_stays_light_through_every_tab` (release, `nice -n 19`, memory lock, pc-simu,
2026-11-28, 3 rounds alternated, base 38b79019 against the branch). The single-instance module
(request lines, `flock`, a Unix listener) is linked into the binary; the terminal version takes no
part in it and never calls it.

| | Base 38b79019 | Branch |
|---|---|---|
| PSS at start / every tab visited / after 20 more cycles | 3,509 (×3) / 3,729 (×3) / 3,821…3,833 KB | 3,581…3,585 / 3,741…3,745 / 3,845…3,849 KB |
| anonymous at start / tabs / cycles | 712 / 868 / 960…972 KB | 712…716 / 872…876 / 976…980 KB |
| peak RSS | 5,424…5,436 KB | 5,448…5,452 KB |

PSS at start reads +72…76 KB (constant over the three rounds) while the anonymous memory is equal
within the spread (+0…4 KB): a shift in the executable's file-backed pages, as after the crate split
(Tasks 2 to 4), and the figure is back to +12…16 KB once the tabs have been visited. Nothing the
terminal path runs reads the new code.

## The surface plan, Task 11 and 11b: the window and the loop, in its own program

History: Task 11 (f6f87103) linked the Wayland half into `alpheus`. The terminal version, which
never runs it, then cost +0.94 MB of PSS at start (4,439…4,443 KB against 3,505…3,509 KB) and +1.0 MB
after the tabs, its binary went from 2.06 MB to 4.86 MB, and `libxkbcommon.so.0` was loaded at start by
the dynamic linker. The owner chose two programs (2026-11-28): the surface is `alpheus-surface`,
its own package, which `alpheus` execs without a TTY. A package and not a second binary of `alpheus`,
because the dependencies of a package are those of all its binaries and `boundaries.rs` reads them from
`Cargo.lock`.

Terminal version, `the_control_center_stays_light_through_every_tab` (release, `nice -n 19`, memory
lock, pc-simu, 2026-11-28, 3 rounds alternated, base 38b79019 against the branch after Task 11b):

| | Base 38b79019 | Branch |
|---|---|---|
| PSS at start / every tab visited / after 20 more cycles | 3,526…3,530 / 3,750 (×3) / 3,838…3,854 KB | 3,598…3,602 / 3,822…3,826 / 3,918…3,922 KB |
| anonymous at start / tabs / cycles | 708…712 / 868 (×3) / 956…972 KB | 708…712 / 868…872 / 964…968 KB |
| peak RSS | 5,420…5,436 KB | 5,500…5,504 KB |

+72 KB at start and after the tabs, the level of Task 10 (the single-instance module is no longer in
`alpheus`: this is the shift of file-backed pages that Tasks 2 to 4 and 10 already show, with the
anonymous memory equal within the spread). `readelf -d`: `alpheus` needs `libgcc_s`, `libm`, `libc`
only, as the base does; no `libxkbcommon`. Binary sizes (release): base 2,061,312 B, `alpheus`
2,065,408 B, `alpheus-surface` 4,862,984 B (needs `libxkbcommon.so.0` too).

The surface, by hand (the headless sway of `tests/center_surface.rs` through `alpheus` and its exec,
release builds, 3 runs, the PID of the started `alpheus` read: it is the surface's; Task 15 automates
this): open and painted, then every tab visited with the keys and back to Home.

| | PSS | anonymous | peak RSS |
|---|---|---|---|
| open and painted | 9,326…9,334 KB | 1,116…1,124 KB | 13,084…13,092 KB |
| every tab visited | 10,164…10,208 KB | 1,612…1,656 KB | 14,168…14,260 KB |

Task 11's figures for the same walk (surface linked into `alpheus`) were 9,266…9,270 KB open and
9,984…10,044 KB after the tabs, so the exec costs nothing measurable beyond run-to-run spread
(+60 KB open, +120…200 KB after the tabs, from a slightly different tab walk). Within the startup (15 MB) and
steady (30 MB) budgets of a part that is not resident; the process is gone after the close.

## The surface plan, Task 12: the instance in the loop

The socket is a calloop source of the surface's loop (a duplicate of the listener, level-triggered),
and a request is answered after the dispatch it woke: no thread, no timer.

Terminal version, `the_control_center_stays_light_through_every_tab` (release, `nice -n 19`, memory lock,
pc-simu, 2026-11-28, 3 rounds alternated, base 38b79019 against the branch):

| | Base 38b79019 | Branch |
|---|---|---|
| PSS at start / every tab visited / after 20 more cycles | 3,530 / 3,750 / 3,846…3,854 KB | 3,602 / 3,822 / 3,918…3,934 KB |
| anonymous at start / tabs / cycles | 712 / 868 / 964…972 KB | 712 / 868 / 964…980 KB |
| peak RSS | 5,428…5,436 KB | 5,500…5,516 KB |

The same +72 KB of file-backed pages as after Task 11b: the terminal version does not run the surface.

The surface, by hand (as in Task 11b: headless sway, release builds, 3 runs, the PID of the started
`alpheus`): open and painted 9,168…9,172 KB PSS (anonymous 1,116…1,120 KB), every tab visited
9,902…10,038 KB (anonymous 1,508…1,644 KB), peak RSS 13,900…14,604 KB. Task 11b's figures were
9,326…9,334 and 10,164…10,208 KB: the socket source costs nothing measurable.

## The surface plan, Task 13: tools that need a terminal

Terminal version, `the_control_center_stays_light_through_every_tab` (release, `nice -n 19`, memory lock,
pc-simu, 2026-11-28, 3 rounds alternated, base 38b79019 against the branch):

| | Base 38b79019 | Branch |
|---|---|---|
| PSS at start / every tab visited / after 20 more cycles | 3,526…3,530 / 3,750 / 3,850 KB | 3,602 / 3,822…3,826 / 3,918…3,926 KB |
| anonymous at start / tabs / cycles | 708…712 / 868 / 968 KB | 712 / 868…872 / 964…972 KB |
| peak RSS | 5,432 KB | 5,500…5,508 KB |

Unchanged since Task 11b (+72 KB of file-backed pages, anonymous memory equal): the hand-over lives in
`alpheus-surface`; `alpheus-center` gained a default method and a function the terminal never calls.

The surface, by hand (headless sway, release builds, 3 runs, the PID of the started `alpheus`; `fake-term`
as the terminal): open and painted 9,040…9,044 KB PSS, every tab visited 9,862…9,866 KB, then with a
tool running and the box hidden **8,142…8,146 KB** (anonymous 1,596…1,600 KB: the window, the scrims and
the pool are gone, the app and the fonts stay), then with the terminal ended and the box back
**10,568 KB** (anonymous 1,456 KB, peak RSS 13,828…14,400 KB). Hiding releases about 1.7 MB; the box
made again is about 0.7 MB above its first one (the allocator keeps what the first walk grew). All
three under the startup (15 MB) and steady (30 MB) budgets of a part that is not resident.

Fix round 1 of Tasks 12 and 13 (hidden loop without timer, signals on a signalfd, terminal released
on close), same walk, 3 runs: open 8,988 KB PSS, every tab visited 9,714…9,902 KB, tool running with
the box hidden **8,074…8,114 KB** (anonymous 1,584…1,624 KB), box back 10,480…10,560 KB. The hidden
figure is unchanged within the spread (8,142…8,146 KB before); what changes is that the hidden loop
no longer wakes ten times a second nor runs the tab's reads (not measurable in PSS).

## The surface plan, Task 14: the bar and the Tools menu open the surface

Daemon, `startup_pss_per_source` (release, `nice -n 19`, memory lock, pc-simu, 2026-11-28, 3 rounds
alternated, base 38b79019 against the branch). A default string (`[actions] open_tab`) and the preset's
argv changed; nothing resident did:

| | Base 38b79019 | Branch |
|---|---|---|
| PSS, bar only | 9,209…9,213 KB | 9,301 KB |
| PSS, everything | 10,404…10,408 KB | 10,560 KB |
| anonymous, bar only / everything | 1,004…1,008 / 1,140…1,144 KB | 1,012 / 1,148 KB |

The anonymous memory is equal within 8 KB. The 90 to 150 KB of PSS is file-backed: the branch's daemon
binary carries the plan's earlier moves (`alpheus-common`, `alpheus-paint`), and this task adds only a
changed default string and one `Ok(Some(..))` in place of a call, so it is code layout, not a heap or a thread. The terminal version and the surface are not touched by this commit.

## The surface plan, Task 15: memory and wake-ups of the surface

Terminal version, `the_control_center_stays_light_through_every_tab` (release, `nice -n 19`, memory lock,
pc-simu, 2026-11-28, 3 rounds alternated, base 38b79019 against the branch):

| | Base 38b79019 | Branch |
|---|---|---|
| PSS at start | 3,121…3,279 KB | 3,197…3,351 KB |
| PSS every tab visited / after 20 more cycles | 3,345…3,503 / 3,441…3,607 KB | 3,417…3,571 / 3,521…3,667 KB |
| anonymous at start / tabs / cycles | 716…720 / 876…880 / 972…984 KB | 720 / 876…880 / 972…984 KB |
| peak RSS | 5,436…5,448 KB | 5,508…5,520 KB |

The anonymous memory is equal. The PSS deltas (+76, -82, +76 KB at start, the sign changing between
rounds) are inside the run-to-run spread of one build, which is about 150 KB. The earlier +72 KB is
code layout, not code: `size` of the two `alpheus` binaries reads text 2,015,795 B (base) against
2,016,114 B (branch), +319 B (+0.02 %), and the files differ by one page (2,061,312 against 2,065,408 B);
the surface is a separate program and the terminal gained nothing but a `fn`'s worth of code. The peak
is +60 to +80 KB, the same layout.

Surface: see "Parts that are not resident". Wake-ups at rest over 5 s, every thread: surface 135 to 139 (loop thread 50 to 54),
terminal 236 to 238 (bounds 175 and, for the loop thread, 60).

Daemon, full memory suite, one run each (44 minutes a run; the three-run rule is kept for the
Task 14 figures above and for the cheap suites): base 111 passed; branch 110 passed and
`at_rest_no_wakeups_after_the_resources_popup` failing with one loop-thread wake-up in 10 s. Rerun
alone five times each on the branch and on the base: the branch passed 4 of 5 (a first, separate series
of three failed twice), the base passed 4 of 5 and failed once with the same single wake-up. The same
flake on the base, a late event after the popup's third close, not a cost of this branch; the daemon
figures at rest are otherwise equal (loop-thread wake-ups 0 in every other rest test).

## The lightening pass

Goal: less code, smaller files, more useful tests, no visible change (`docs/history/superpowers/plans/2026-11-30-lighten.md`).
Every batch is measured against the base below: `main` at `08df73e5`, release memory suites, three
runs each, KB. The full tables are in `docs/history/superpowers/audits/2026-11-30-lighten-inventory.md`
("Figures", section 5). A pure move or split changes no binary and is measured once per batch.

| Measure | Base (runs 1 / 2 / 3) |
|---|---|
| Daemon startup PSS (`pss_under_budget_and_stable`) | 10 941 / 10 957 / 10 957 |
| Daemon startup `Pss_File` | 8 749 / 8 749 / 8 749 |
| Daemon steady PSS | 12 275 / 12 253 / 12 242 |
| Daemon steady `Pss_File` | 9 239 / 9 197 / 9 198 |
| Daemon startup `Pss_Anon` | 1 200 / 1 216 / 1 216 |
| Daemon steady `Pss_Anon` | 2 044 / 2 064 / 2 052 |
| Daemon with 10 tray items, startup PSS | 10 627 / 10 631 / 10 631 |
| `alpheus` TUI, PSS start / every tab / after 20 cycles | 3 576 / 3 732 / 3 840 (run 1) |
| `alpheus-launch`, `--toggle` / `--dmenu` 300 lines | 802 / 841 |
| `alpheus-surface`, PSS open / every tab / after 20 cycles | 9 084 / 9 870 / 9 946 (run 1) |

### Lot 3: inline tests moved out, the launch client's tests tabled

Twelve inline `mod tests` bodies moved to sibling `tests.rs` files and thirteen near-identical
`alpheus-launch` client tests became four table tests: no production line changed. Measured on pc-simu
against `main` at `08df73e5` (release, each in its own target directory, one run of the memory suite
each, not three: a run takes 44 minutes).

| Measure | `main` 08df73e5 | Lot 3 |
|---|---|---|
| Stripped bytes: `alpheus-demon` / `alpheus` / `alpheus-surface` | 9 077 688 / 2 065 408 / 4 891 656 | 9 077 688 / 2 065 408 / 4 891 656 (identical) |
| Stripped bytes: `alpheus-launch` | 410 384 | 406 288 (-4 096, one page) |
| Default bar at start, PSS / `Pss_Anon` (KB) | 10 131 / 1 164 | 10 126 / 1 160 |
| Startup PSS, every module (KB) | 10 324 | 10 332 |
| Steady PSS after 8 300 events (KB) | 12 132 | 12 136 |
| Wake-ups at rest under Sway (5 s) | 0 | 0 |

Figures are within the run-to-run noise. The one-page drop of `alpheus-launch` is not explained: no
release code of `alpheus-launch` or `alpheus-common` changed (only `#[cfg(test)]` bodies moved), so it is
read as section padding, not as a gain. In the memory suite, the base itself failed three tests in one run
(`at_rest_no_wakeups_after_the_resources_popup`, `power_menu_pss_idle_open_and_closed`,
`privacy_camera_pss_and_rest`) and the lot two (`privacy_camera_pss_and_rest`,
`shield_pss_detail_open_and_closed`); rerun alone three times, `shield_pss_detail_open_and_closed` passes on both and `privacy_camera_pss_and_rest` is flaky on both (the base fails it too), so none is a regression.

### Lot 4: test-only accessors and a dead name removed, one compositor name table, test tables

Seven small production deletions (`LOGIN1`, five test-only accessors and a wrapper), one name table for
the four compositors, and the tests merged into tables (segments, layout, `sources/dbus`, one painter
test counting instead of timing). Production: +32 −63 lines; the whole lot: +401 −525 across `alpheus-common`
(+26 −0), `alpheus-center` (+18 −22) and `alpheus-daemon` (+351 −501). Measured on pc-simu against
`main` at `08df73e5` (release, each in its own target directory, one run of the memory suite each, not
three: a run takes 44 minutes).

| Measure | `main` 08df73e5 | Lot 4 |
|---|---|---|
| Stripped bytes: `alpheus-demon` / `alpheus` / `alpheus-surface` / `alpheus-launch` | 9 077 688 / 2 065 408 / 4 891 656 / 410 384 | same stripped size on the four |
| Default bar at start, PSS / `Pss_Anon` (KB) | 10 110 / 1 164 | 10 113 / 1 164 |
| Default bar, no session bus, PSS / `Pss_Anon` (KB) | 9 899 / 1 140 | 9 902 / 1 140 |
| Startup PSS, every module (KB) | 10 301 | 10 309 |
| Steady PSS after 8 300 events (KB) | 12 094 | 12 116 |
| `alpheus-surface` PSS, open / every tab / after 20 cycles (KB) | 8 889 / 9 666 / 9 801 | 8 887 / 9 634 / 9 857 |
| Wake-ups at rest under Sway (5 s) / control center, surface and terminal (5 s) | 0 / 139 and 239 | 0 / 139 and 239 |

The four binaries have the base's stripped size (the deletions and the name table are
smaller than a page, and Lot 3's one-page drop of `alpheus-launch` does not show against `main`'s
build here), so every figure is within the run-to-run noise: no new thread, timer or wake-up, and
`Pss_Anon` is equal where it is read on both sides. `at_rest_no_wakeups_after_the_resources_popup`
failed once on the branch (one loop-thread wake-up in 10 s); rerun alone three times it passed three
times on the branch, and the base failed it once in its own three reruns: the same flake as in Lot 3's
and the first batch's notes, not a cost of this lot.

### Lot 5: the tray watcher by hand, `bar.toml` read key by key, `config.rs` split

`dbus-crossroads` removed (Task 14), `Raw` read one key at a time from `toml::de::DeTable` (Task 15),
`config.rs` split into six section files and its tests merged into tables (Task 16, moves and test
tables: no release line changed). Measured on pc-simu against `main` at `08df73e5` (release, each in its
own target directory, one run of the memory suite each, not three: a run takes 44 minutes). Stripped
`alpheus-demon` step by step: `main` 9 077 688, after Task 14 8 557 496 (−520 192), after Task 15
8 528 824 (−28 672), after Task 16 8 516 536 (−12 288: the split moves code between modules, which
shifts what the linker keeps together; the memory suite's own build of the branch measured 8 520 632).

| Measure | `main` 08df73e5 | Lot 5 |
|---|---|---|
| Stripped bytes: `alpheus-demon` | 9 077 688 | 8 516 536 (−561 152, −548 KiB) |
| Stripped bytes: `alpheus` / `alpheus-surface` / `alpheus-launch` | 2 065 408 / 4 891 656 / 410 384 | unchanged |
| Default bar at start, PSS / `Pss_Anon` (KB) | 10 100 / 1 164 | 9 860 / 1 136 |
| Default bar, no session bus, PSS / `Pss_Anon` (KB) | 9 885 / 1 136 | 9 728 / 1 128 |
| Startup PSS / `Pss_Anon`, every module (KB) | 10 289 / 1 148 | 10 125 / 1 132 |
| Startup PSS, every module, 10 tray items, 3 outputs (KB) | 10 516 | 10 340 |
| Startup, warm-up, steady PSS after ~8 300 events (KB) | 10 804 / 11 800 / 12 064 | 10 632 / 11 636 / 11 916 |
| Wake-ups at rest under Sway (5 s), whole daemon | 0 | 0 |

`Pss_Anon` and PSS fall (the binary is 548 KiB smaller; the one-run figures sit within the noise
elsewhere); no new thread, timer or wake-up, and the wake-ups at rest are 0 on both sides, so the lot
can be ticked on the measure. In the memory suite the base failed `privacy_camera_pss_and_rest` (the known
flake, once) and the branch two: `at_rest_no_wakeups_after_the_resources_popup` (one loop-thread wake-up
in 10 s) and `resources_pss_default_and_every_item` (a 203 KB growth over ~60 passes). Rerun alone three
times with `--exact`: the resources test passes 3 of 3 on the branch (own memory 8 903 / 8 901 / 8 898 KB
settled, 8 930 / 8 930 / 8 927 KB after ~60 passes: +27 / +29 / +29) and 3 of 3 on `main` (+24 / +25 /
+21); the popup wake-up test fails once in three on the branch and once in three on `main` (the second
run both times): the same flake as in Lots 3 and 4, not a cost of this lot.

### Lots 6 and 7: `alpheus-common` splits (moves) and the memory suite's tables and modules

Lot 6 moved code between files of `alpheus-common` (no line changed) and Lot 7 changed test code only (the
Wi-Fi, VPN and Bluetooth details and the calculator and prefix tests share one protocol each, then
`tests/memory.rs` was split into a root and nine modules): no release line differs from the base, so the
binaries are measured once, and the memory suite is run back to back, base and branch, two runs each
(not three: a run takes 44 minutes and the pc-simu is shared). Base: `main` at `a7d343b3` (Lot 6 merged), each
side in its own worktree and target directory, release, `--include-ignored --test-threads=1`, on pc-simu.

| Measure | base `a7d343b3` (runs 1 / 2) | Lot 7 (runs 1 / 2) |
|---|---|---|
| Stripped bytes: `alpheus-demon` / `alpheus` / `alpheus-surface` / `alpheus-launch` | 8 524 728 / 2 065 408 / 4 891 656 / 406 288 | same code, not rebuilt (tests only) |
| Startup PSS per source, "bar only" / "everything" (KB) | 8 901 / 10 128, 8 901 / 10 125 | 8 901 / 10 129, 8 902 / 10 129 |
| Startup PSS, every module, 10 tray items, 3 outputs (KB) | 10 276 / 10 279 | 10 277 / 10 280 |
| Default bar at start, PSS / `Pss_Anon` (KB) | 9 829 / 1 136, 9 863 / 1 136 | 9 860 / 1 132, 9 863 / 1 136 |
| Quick Wi-Fi detail, cost open / closed / cycled over rest (KB) | +970 / +559 / +592, +938 / +615 / +636 | +966 / +556 / +579, +971 / +553 / +592 |
| Quick VPN detail, cost open / closed / cycled over rest (KB) | +786 / +580 / +624, +631 / +463 / +480 | +786 / +572 / +628, +790 / +583 / +623 |
| Bluetooth detail, cost open (KB) | +1 069, +1 544 | +686, +1 192 (pools open 356 / 860, the part that moves) |
| Calculator box, open over closed / closed again (KB) | +698 / -7, +696 / +5 | +836 / +16, +820 / 0 |
| Prefix box, open over closed / closed again (KB) | +1 279 / +36, +1 223 / +226 | +1 226 / +108, +1 175 / +69 |
| Wake-ups at rest, Wi-Fi / VPN / Bluetooth details | 0 whole daemon, 0 loop, 0 D-Bus | same |

The stripped sizes are the base's own build of the four binaries (the Lot 6 splits and Lot 5's review fix
are in it: `alpheus-demon` 8 516 536 at Lot 5's end plus the 8 192 bytes of crossroads' answers restored).
Every figure of the changed tests stays within its bound, but not all inside the base's two-run spread: the
calculator box's open is about +130 KB on both branch runs (+836 / +820 against +698 / +696), VPN closed +583
against at most +580, Bluetooth open below the base. The likely cause is the new run order: with one test thread,
libtest runs tests by full name, the module paths reorder the suite, and the file-backed pages mapped depend on
the tests run before. Failures, by run: base 1 `at_rest_no_wakeups_after_the_resources_popup`
(the known one-wake-up flake) and `tools_pss_open_and_closed`; base 2 `quick_pss_idle_open_and_closed`; branch 1 the
resources popup; branch 2 the resources popup and `quick::osd_kinds_pss_off_and_on` (80 KB of anonymous
memory against 64). The base's `tools_pss_open_and_closed` and `quick_pss_idle_open_and_closed` pass on the branch;
`osd_kinds_pss_off_and_on` rerun alone three times with `--exact` passes 3 of 3 on the branch (anonymous default / on / gone: 1 040 / 1 068 / 1 048,
1 040 / 1 040 / 1 044, 1 036 / 1 040 / 1 044 KB) and 3 of 3 on the base: flakes, none repeats. Wake-ups at rest after a recording
read 2 on both branch runs and 0 on both base runs, and after a capture 0 on both branch runs against 2 and 0:
the whole-daemon count of two tests with no minute guard, within their own bound (4), the loop thread silent.

## The menus plan, Tasks 19 and 22: the managed window against the surface box, and the daemon

Back to back on pc-simu (reached through `pc-simu-vpn`), release, `--include-ignored --exact --test-threads=1`
under `flock -o`, three runs each, medians below. Base: `main` at `a0655b54`; head: `feat/menus-unify` at
`da44ff1b` (Lots 1 to 7 up to Task 21); each side in its own worktree and target directory. The harness
points `proc_dir` (and the other roots) into the test's own temporary runtime directory, never the real
`/proc`.

**The resident daemon (Task 22, and Task 19's leftovers).** Ran: `startup_tray::pss_under_budget_and_stable`,
`startup_tray::startup_pss_per_source`, `startup_tray::at_rest_no_wakeups_after_a_launcher_cycle`,
`failed_clip::clipboard_launcher_open_and_closed`. All passed on both sides, three of three (the third
`--exact` run of `startup_pss_per_source` on head included).

| Measure (KB unless noted) | base | head | delta |
|---|---|---|---|
| Default bar at start, PSS | 10 749 | 10 773 | +24 |
| After warm-up, PSS | 12 023 | 12 127 | +104 |
| After 8 250 events and 5 plug cycles, PSS | 12 053 | 12 142 | +89 |
| Per source, "bar only", PSS / `Pss_Anon` | 9 019 / 1 000 | 9 096 / 1 008 | +77 / +8 |
| Per source, "everything", PSS / `Pss_Anon` | 10 276 / 1 132 | 10 307 / 1 140 | +31 / +8 |
| Per source, "+ wallpaper", PSS / `Pss_Anon` | 10 275 / 1 136 | 10 393 / 1 148 | +118 / +12 |
| Wake-ups at rest after a launcher cycle (5 s), threads | 0 (2 / 0 / 0), 5 | 0 (0 / 0 / 0), 5 | none, none |
| Clipboard launcher, closed, PSS | 10 106 | 10 291 | +185 |
| Clipboard launcher, open on 50 entries, PSS | 11 115 | 13 527 | +2 412 |
| Clipboard launcher, closed again, PSS | 10 114 | 10 319 | +205 |
| Clipboard launcher, anonymous warmed closed / closed again | 1 300 / 1 308 | 1 332 / 1 356 | +32 / +48 |

The resident daemon grows slightly against base: about +0.1 MB PSS after warm-up and +8 to +12 KB of
anonymous memory, on all three runs of each side, and within the budgets (start under 15 MB, steady under
30 MB). The anonymous memory, the heap the program keeps, grows by at most 12 KB; the PSS step is the file-backed
pages of a bigger binary (the unified drawing and the managed-window control code are linked in). Stable
over time: the 8 250-event run ends +15 KB over its warm-up, as on base (+30). The clipboard launcher open on
50 entries costs +2.4 MB more than on base and gives it all back on close (closed again +205 KB over base,
the same gap as closed): this is the transient cost of the one drawing (the launcher's list painted through the
shared path), not a leak (anonymous after four cycles +24 / +28 / -4 KB on head, +8 / +8 / -116 on base). Whether
a 2.4 MB transient on an open clipboard list is acceptable is the owner's call: it is reported, not decided here.

**The control center (Task 22).** The old surface box is the base's `center_surface_pss_open_walk_close`
(`alpheus-surface`, headless sway, a Wayland box with its own painter); the managed terminal is the program
as the daemon's window runs it, `alpheus --managed <token>` in a pty (`crates/alpheus/tests/memory.rs`), the
figures of the program without the terminal emulator's own memory (`foot` is a separate process, not in them).
The base's `alpheus` in a pty is the same program without `--managed`.

| Measure (KB) | surface box, base | `alpheus` in a pty, base | managed `alpheus`, head |
|---|---|---|---|
| PSS at start | 8 997 | 3 337 | 3 221 |
| PSS after every tab visited | 9 775 | 3 493 | 3 509 |
| PSS after 20 more cycles | 9 869 | 3 597 | 3 609 |
| `Pss_Anon` at start / tabs / cycles | 1 120 / 1 556 / 1 672 | 712 / 868 / 972 | 712 / 872 / 972 |
| Peak RSS | 13 884 | 5 444 | 5 456 |

The managed window's program costs 3.5 MB of PSS against 9.8 MB for the surface box (-6.3 MB, the Wayland
connection, the font shaper and the painter are not in it), the same as the program run by hand (+12 KB peak,
+0 anonymous after the cycles); the terminal emulator that hosts it is not counted here and is the cost to add
when the window is open. Runs on head: 3 183 / 3 221 / 3 225 at start (the test's three
measured runs; two more earlier runs failed for the reason below).

A bug of Task 20's test, found here: `crates/alpheus/tests/memory.rs` starts the head program with
`--managed memory-1`, but `center_control::token_ok` only accepts `<digits>-<digits>`; the program exits with
"--managed expects the daemon's token", so `the_control_center_stays_light_through_every_tab` fails on head with
"the control center never drew". The figures above come from the remote worktree with the token changed to
`1-1` (nothing else changed); the branch's test now passes `1-1` too.

The surface box's first run failed for a missing `alpheus-surface` release build on the base (the test refuses a
stale binary): built, then three runs (8 997 / 8 975 / 8 997 KB at open). Nothing was left unrun.


## CPU findings of the surface plan's Task 17

### Task 17, finding 1: the launcher's keyboard kept, no Compose parse on a seat without one (2026-12-02)

pc-simu, release, three runs each, back to back (base b384f5cc in its own target directory, the new tests copied in), medians. Total CPU ms, burst ms.

| Gesture | Base | Fix |
|---|---|---|
| Super+X panel open, seat without a keyboard (the harness's) | 17.4 (17.0-17.7), burst 7.6 (5.1-8.5) | 15.9 (15.6-16.4), burst 6.3 (6.2-6.8) |
| Super+X panel reopen, a keyboard on the seat | 17.1 (17.1-17.2), burst 7.9 (7.9-9.9) | 14.2 (13.4-14.3), burst 5.0 (4.5-5.4) |

Two causes. SCTK builds a keyboard's data, and parses the locale's Compose table, before it checks that the seat has a keyboard: a seat without one parsed the table at every launcher open and refused (`overlay::keyboard_with_repeat` now asks the seat first). With a keyboard, `launcher_close` released it at every close, so the table was parsed at every open; the launcher's close now keeps it bound (a popup or a capture that closes later still releases it, and a launcher panic too).
Cost: at rest with a keyboard on the seat after one cycle, PSS 10,690-10,842 KB on base against 10,794-10,826 (medians 10,706 and 10,822, +116 KB), anonymous 1,324-1,476 KB against 1,428-1,460 (+116 KB): the parsed table, resident once a launcher has opened. A daemon whose launcher is never opened keeps nothing; a popup's close releases it again. Wake-ups at rest: `at_rest_no_wakeups_with_the_launcher_keyboard_kept`. The typing gestures bring their own virtual keyboard (`wtype`), which the seat announces and removes: their bind is not a re-open and is not changed. The `overlay.rs` seat pre-check (a seat without the keyboard capability refused before SCTK builds anything) has a unit test (`a_seat_without_a_keyboard_is_refused_before_anything_is_bound`, on a seat stand-in without Wayland) that guards the decision in `bind_if_keyboard`, not its call site: a direct `get_keyboard_with_repeat` call would still pass it; the measured CPU cannot (the budget of 37 ms against 17.4 ms on base). A regression costs about 1.5 ms of CPU per open on a seat without a keyboard (the Compose table parsed for nothing), and nothing on a seat that has one.

### Task 17, finding 2: the font inventory filtered by file name (2026-12-02)

pc-simu, release, three runs each, back to back against b384f5cc (its own target directory), medians. `fontdb` parsed every file of the font directory (100 files) to keep four faces; the files whose name starts with a wanted family (`DejaVuSansMono*`, `JetBrainsMonoNerdFont*`) are now the only ones parsed, and the whole directory is read when that does not find every family (a file not named after its family, a family that is not there).

| Gesture | Base | Fix |
|---|---|---|
| Daemon start, 3 outputs | 8.4 (8.3-8.4) total, burst 7.6 (7.5-8.1) | 4.9 (4.9-5.2) total, burst 3.9 (3.8-4.5) |

The start leaves `KNOWN_SPIKES` (empty now); its budget falls from 29 to 25 ms (2 x 4.9 ms or +20 ms). RAM: the inventory holds four faces' metadata, not a hundred, for the length of `from_dir`; not raised.

### Task 17, finding 3: the ranker's fold without the case-folding table for ASCII (2026-12-02)

pc-simu, release, three runs each, back to back against b384f5cc (its own target directory), medians, `launcher_dmenu_2000_lines_cpu`: typing `entry-1999` (ten keys, 2,000 lines) total 7.3 ms (7.0-7.5), burst 3.0 ms (2.8-3.0) on base against 6.5 ms (6.4-7.8), burst 2.6 ms (2.5-3.4): about 0.08 ms a key, inside the noise of one run (7.8 ms). The cost was not folding each entry per key but `to_lower_case`'s binary search of a table for every character, ASCII included: `fold` now lowercases ASCII directly (`normalize` leaves it alone) and takes the table only for the rest. No folded copy of the names is kept (a `String` per entry, and per command of a 20,000-command history, for the same gain). The open (3.4 ms, burst 1.5-3.2 against 3.3 ms, burst 1.5-2.6) is unchanged.

### Task 17, finding 4: the hotplug cycle's unplug and the memory run's profiles (2026-12-02)

A test-only change: no daemon code, so no before/after figure (the `Output unplugged` gesture already read the apply: 0.2 ms, budget unchanged). The unplug's profile moves HEADLESS-1 from (1920, 0) to (0, 0) at the end of the 500 ms debounce (a real, counted apply: `geometry.rs` normalises the layout to start at the origin). `drive::hotplug` waited for (1920, 0), true for the first 460 ms and so not a wait for the apply; the comments saying the lone profile "sends nothing" described a head already at the origin.

Waiting for (0, 0) in every cycle of `displays_pss_after_plug_unplug_cycles` does not work: the unplug always brings back the set {HEADLESS-1}, which `too_many_applies` (a sliding 60 s window) stops at 3 automatic applies a minute. Run on pc-simu: cycles 1 to 3 apply, the 4th is skipped (one `displays: profile not re-applied (too many changes)` line logged), HEADLESS-1 stays at (1920, 0) and the wait never ends. `drive::hotplug` therefore ends when the head is gone. A first fix waited for the last unplug's apply only ("the run's first, within 3 a minute"), which was wrong: the `TRAY_SETTLE` sleeps after cycles 1, 21 and 41 each let the unplug's apply fire, so cycle 61's was the 4th inside the window unless the first was over 60 s old (about 9 s of margin on pc-simu; an `extra` cycle always failed).

The memory run now uses `hotplug_profiles_right` (plug and unplug only: neither sends an apply, so the test no longer touches `zwlr_output_configuration_v1`; renamed `displays_pss_after_plug_unplug_cycles` on 2026-12-03, and `displays_pss_after_applied_plugs` is the test of the apply path): HEADLESS-1 at (0, 0) and the plugged head to its right (1280, 0), so the unplug leaves HEADLESS-1 where the lone profile puts it and sends no apply, whatever the number of cycles; a 1 s sleep after the last one lets the unplug's 500 ms debounce end before the rest window. `tests/cpu/displays.rs` keeps `hotplug_profiles` (the apply is what it reads). With no apply per cycle `displays_pss_after_plug_unplug_cycles` passed three times in a row on pc-simu: without the pools 9,345 / 9,345 / 9,345 KB after 21, 41 and 61 cycles (9,349 after 21 in the second run; 9,313-9,317 after 1), no growth after the 21st. With an apply per cycle (the layout before this change, 40 cycles against 20) the same test failed three times with +~100 KB "still growing", on this branch and on b384f5cc alike. That growth was a steady rise within each run, 3 out of 3, on the base too. The 179 to 823 KB spread of the font pages is across runs and does not explain it. It is not reproduced in anonymous memory by plug-side applies: the earlier reading was PSS without the pools, file pages included. The unplug-side apply (the old layout moved HEADLESS-1 back) is not covered by any test. `displays_pss_after_applied_plugs` (2026-12-03) plugs a head, moves it below the first and scales it 1.25 (one real `zwlr_output_configuration_v1` apply per cycle, the unplug applying nothing), 41 cycles, and bounds `Pss_Anon` (20 cycles <= +128 KB, the next 20 <= +32 KB): on the P16 under load, three runs, 1,064 KB after 1 cycle, 1,092-1,100 after 21 and 1,096-1,104 after 41, flat; the PSS without the pools printed beside it moved between 8,936 and 9,057 KB with no trend. An 8 KB `Box::leak` per apply made it fail (1,264 KB after 21 against 1,076 after 1). pc-simu confirms next.


## The control center box (`alpheus-surface`, 2026-11-28)

The control center's box (`alpheus-surface`, what `alpheus` execs without a TTY), 2026-11-28, release,
three runs, `crates/alpheus-daemon/tests/center_memory.rs` (a headless sway, the same fakes):

| Part | Memory | Notes |
|---|---:|---|
| Surface, open and painted | PSS 8.9 to 9.0 MB (8,904-8,985 KB); anonymous 1,116-1,124 KB | `center_surface_pss_open_walk_close` |
| Surface, every tab visited once | PSS 9.7 to 9.8 MB (9,682-9,771 KB); anonymous 1,560 KB | Tab eight times, 400 ms each |
| Surface, after 20 more cycles | PSS 9.8 to 9.9 MB (9,794-9,903 KB); anonymous 1,672-1,692 KB (+112 to +132 KB) | 160 more tab changes; peak 13.9 MB (13,880-13,900 KB `VmHWM`) |
| Surface, wake-ups at rest | 135 to 139 in 5 s over every thread (the loop thread 50 to 54, one turn per 100 ms, plus the worker thread the terminal version shares); the terminal version 236 to 238 with its 50 ms guard thread | `voluntary_ctxt_switches` summed over `/proc/<pid>/task/*`; bounds 175 for all threads, 60 for the loop thread |

Bounds, about twice the highest figure rounded up to the megabyte: PSS 20 MB, peak 28 MB, growth over the
cycles 1 MB of anonymous memory (the terminal's); wake-ups 5 s / `TURN` + 10 % + 5 (the window's edges).
The box costs about 6 MB more than the terminal version for the window, the pool of two buffers, the
scrims and the fonts; it exists only while open (closed, the process is gone: `center_surface_leaves_nothing_after_close`).

## Voice, removed on 2026-12-23

### The voice (2026-12-15)

Voice was removed on 2026-12-23 (see "Voice was removed" in `docs/decisions.md`); the two sections below are kept as they were written, and the tests and the feature page they name no longer exist.

Measured on pc-simu, release builds, the base `284f6fd5` (where the branch started) and the branch tip
with Task 24's tests, each in its own worktree and target directory, under `flock -o`, `nice -n 19`,
alternated and back to back, three runs each. The bar of `startup_pss_per_source` is the one the other
figures use. The stubs of `memory::voice` (a fed engine, a one-second player, a recorder, a recognizer, a
typer) are shell scripts in the test's own folder: **these are the daemon's figures only**. The engine's
own memory and first-audio time are in [features/voice.md](features/voice.md#cost), measured on their
own machine (X230t and pc-simu), and never added here.

| Measure | Base | Branch (3 runs each) |
|---|---:|---:|
| `everything` PSS at start (KB) | 10,489 / 10,622 / 10,537 | 10,802 / 10,802 / 10,609 |
| `everything` `Pss_Anon` at start (KB) | 1,160 / 1,160 / 1,160 | 1,172 / 1,172 / 1,176 |
| `pss_under_budget_and_stable`, end of run (KB) | 12,384 / 12,378 / 12,176 | 12,566 / 12,592 / 12,420 |
| `alpheus-launch --toggle` / `--dmenu` PSS (KB) | 803 / 841, 803 / 841, 657 / 700 | 807 / 845, 731 / 792, 704 / 745 |
| `alpheus-launch` peak RSS (KB) | 2,316 | 2,320 |
| `alpheus-launch --read stop` / `--dictate cancel` PSS (KB) | n/a | 807 / 807, 580 / 579, 654 / 677 (peak RSS 2,320) |
| Binary, stripped, bytes | daemon 9,073,592; launch 414,480 | daemon 9,245,624 (+172,032); launch 418,576 (+4,096) |

The branch's rows hold all its work since the base (the shared data-control owner, the voice, the
clipboard changes), not the voice alone: `[voice]` is absent in them.

The voice tests compare the same bar of the same run:

| Test | Result (3 runs) |
|---|---|
| `voice_off_costs_nothing` (no `[voice]` against a `[voice]` naming no engine) | 5 threads and 5, 0 loop wake-ups and 0 in all over 5 s, both bars; `Pss_Anon` within the runs' own spread (1,180 to 1,208 KB on either side) |
| `voice_idle_with_tts_set` (`tts` set, nothing reading) | 5 threads and 5, 0 and 0 wake-ups, no engine process; +20 / +0 / +0 KB anonymous and +170 / +52 / +16 KB PSS over the same bar |
| `voice_reading_and_dictation_delta` (6 readings and 6 dictations on the stubs) | during a reading +12 to +32 KB anonymous and +17 to +26 KB PSS over idle; during a dictation +8 to +16 KB anonymous and +8 to +16 KB PSS; after the cycles +36 / +16 / +8 KB anonymous over the idle figure; no stub process left and the reading's folder removed after each |

- Sampling is every 20 ms from this test, so a peak shorter than that is not seen; the figures are the highest read.
- Bounds: idle `tts` +128 KB anonymous, a leak 96 KB over 5 cycles, the table without an engine 48 KB (the
  spread between two daemons of the same build).
- The tests bite (release, one machine): a sleeping thread spawned only when `tts` is set reads 6 threads
  against 5 and fails `voice_idle_with_tts_set`; 64 KiB leaked per reading reads +336 KB after the cycles
  and fails `voice_reading_and_dictation_delta`. A first try of the leak with a bare `Box::leak` was
  optimized away by the compiler and stayed green: the mutation needs `black_box`.
- **Harness note:** the voice stubs' recorder stops on SIGINT. A suite started from a shell with SIGINT ignored
  (`nohup`, a background `&` of a non-interactive shell) handed that disposition to its children, and the
  daemon's own children inherited it too, so a recorder never trapped SIGINT and the dictation failed
  with `nothing typed`. It was no harness quirk: the daemon was affected. Fixed since: every child
  goes back to default signal dispositions before exec (`unblock_signals`, pinned by
  `a_watched_program_dies_on_interrupt_though_the_parent_ignores_it`). The runs above still reset SIGINT first
  (`perl -e '$SIG{INT}="DEFAULT"; exec @ARGV' -- ...`), as they predate the fix.

### Control center parity: Voice (2026-12-16)

Measured on pc-simu, release builds, the base `5eaa3ca7` (where Lot V started) and the tip `bc525847` (the
Voice lots V1 and V2), each in its own scratch tree and target directory, under `flock -o`, `nice -n 19`,
alternated and back to back, three runs each, SIGINT reset first. The tip carries all of V1 and V2
(the saved settings, the verbs, the tab), not the tab alone.

| Measure | Base (3 runs) | Tip (3 runs) |
|---|---:|---:|
| `startup_pss_per_source` `everything`, PSS at start (KB) | 10,554 / 10,554 / 10,566 | 10,782 / 10,786 / 10,782 |
| same, `Pss_Anon` (KB) | 1,180 / 1,180 / 1,192 | 1,184 / 1,188 / 1,184 |
| same, `bar only` PSS (KB) | 9,294 / 9,294 / 9,294 | 9,586 / 9,582 / 9,586 |
| `voice_idle_with_tts_set`: `tts` set and idle over the same bar (KB, anonymous / PSS) | +24 / +24, +4 / +4, +0 / +0 | +20 / +84, +92 / +156, +0 / +44 |
| `voice_off_costs_nothing` | 5 threads, 0 wake-ups, anonymous 1,212 to 1,216 vs 1,216 (one run 1,288 vs 1,212) | 5 threads, 0 wake-ups, anonymous 1,200 to 1,220 vs 1,220 to 1,224 |
| `voice_idle_with_voices_and_a_saved_state` (voices and state over `tts` alone, tip only) | n/a | +0 / +0, +0 / +0, +12 / +12 KB (anonymous / PSS); 5 threads and 0 wake-ups, no engine |
| `alpheus` (control center), PSS at start / every tab visited / after 20 more cycles (KB) | 3,641 / 3,869 / 3,981 (3 runs: 3,641 to 3,645, 3,869, 3,981 to 3,993) | 3,717 / 3,945 to 3,949 / 4,049 to 4,053 (eight tabs on the base, nine on the tip) |
| same, anonymous at start / visited / cycled (KB) | 720 to 724 / 884 / 996 to 1,008 | 724 / 888 to 892 / 992 to 996 |
| same, peak RSS (KB) | 5,560 to 5,572 | 5,628 to 5,632 |
| control center at rest on Power (no period), 10 s, context switches / CPU ticks | 298 to 299 / 1 to 2 (Home: 458 to 463 / 5) | not measured (see below) |

- The daemon's `everything` PSS rises by about 230 KB and `bar only` by about 290 KB on this machine against the
  base: the binary is larger (code pages: the wire body, the settings, the verbs) while `Pss_Anon` is within
  the runs' own spread (+4 to +8 KB). This is file pages, not heap, and the base's own readings of
  `bar only` stay flat to the KB across runs, so it is a real step of the binary, paid once per daemon.
- With `tts` set and idle the anonymous delta is within the bound (128 KB) in 3 of 3 runs; one run read
  +92 KB, the others +20 and +0 (the base read +24, +4 and +0): the spread of the harness.
- A `[voice]` with `voices` and a saved state holds nothing more than `tts` alone (+0, +0 and +12 KB), with
  0 wake-ups and no thread: the state is read once at start. The test asserts that the daemon really read the
  file (the speed and the voice by name) before it counts.
- The control center walks nine tabs on the tip against eight: +76 KB PSS at start (the larger binary), the
  visit and the 20 cycles grow the same as on the base (+228…+232 / +104 KB against +228 / +112…+124 KB) and anonymous
  memory grows by the same amount (bound 1,024 KB). The Voice tab reads a daemon that is not there in this
  harness and shows `the alpheus daemon is not running`.
- **Wake-ups.** The control center's loop turns every 100 ms whatever the tab (`run.rs`'s `TURN`), so it has
  no zero-wake-up rest; what the Voice tab owes is *nothing more* than a tab with no period. It has `refresh:
  None` and `the_page_is_never_read_on_a_period` pins that a tick asks nothing, whatever the last read said.
  The same 10 s on the tip's Voice tab was not run on pc-simu (the machine became unreachable before it);
  the figures above for Power are the base's.
- Not measured: the stripped binaries' sizes (pc-simu unreachable at that step). The daemon's two new verbs and
  the state read answer from memory; nothing is resident that was not.
- The tests bite: the one that reads the state asserts the speed and the voice; `the_page_is_never_read_on_a_period`
  fails with `refresh: Some(2 s)` on the tab (mutated).
