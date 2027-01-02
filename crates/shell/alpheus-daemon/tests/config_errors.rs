//! The words `bar.toml` errors are shown in, pinned per section of the file, so that how the file
//! is read (one derive, or section by section) never changes what the user is told. Only the message
//! reaches the user (`bar.toml invalid: {message}, line {n}`): the key path and column of the parser
//! are dropped, a quoted value is hidden as `"…"` (`config::unquoted`), and every error names the
//! line it is on, which this test requires apart from the words.

use alpheus_config::bar::bar_config::BarConfig;

/// One bad value per section `Raw` holds (an unknown key, a wrong type, an out-of-range number), then
/// the top level's own (unknown key, TOML syntax, a repeated key, a section that is not a table), then
/// files with two errors, which report the first one in the keys' alphabetical order (the parser's table is a sorted map).
const WORDS: &[(&str, &str)] = &[
    (
        "bogus = 1",
        "unknown field `bogus`, expected one of `modules`, `height`, `font`, `clock`, `workspaces`, `actions`, `resources`, `battery`, `volume`, `bluetooth`, `tray`, `media`, `privacy`, `failed`, `notifications`, `osd`, `quick`, `power`, `timer`, `keyboard`, `clipboard`, `displays`, `hooks`, `shield`, `captures`, `auto`, `network`, `custom`, `bindings`, `tooltips`",
    ),
    ("modules = [", "unclosed array, expected `]`"),
    ("font = 3", "invalid type: integer `3`, expected struct FontConfig"),
    ("height = 1\nheight = 2", "duplicate key"),
    ("[font]\nsize = 1\n[font]\nsize = 2", "duplicate key"),
    ("modules = \"clock\"", "invalid type: string \"…\", expected a sequence"),
    (
        "modules = [\"nonesuch\"]",
        "unknown variant `nonesuch`, expected one of `launcher`, `workspaces`, `window`, `keyboard`, `media`, `privacy`, `shield`, `failed`, `volume`, `network`, `vpn`, `bluetooth`, `battery`, `peripherals`, `resources`, `tray`, `notifications`, `osd`, `quick`, `displays`, `custom`, `timer`, `clock`, `power`",
    ),
    ("height = \"tall\"", "invalid type: string \"…\", expected u32"),
    ("height = -1", "invalid value: integer `-1`, expected u32"),
    ("tooltips = \"yes\"", "invalid type: string \"…\", expected a boolean"),
    ("[font]\nbogus = 1", "unknown field `bogus`, expected one of `family`, `size`, `fallback`"),
    ("[font]\nsize = \"big\"", "invalid type: string \"…\", expected f32"),
    (
        "[clock]\nbogus = 1",
        "unknown field `bogus`, expected one of `format`, `date`, `calendar`, `week_numbers`, `center`, `zones`, `calendars`",
    ),
    ("[clock]\nformat = 3", "invalid type: integer `3`, expected a string"),
    ("[workspaces]\nbogus = 1", "unknown field `bogus`, expected `command` or `dots`"),
    ("[workspaces]\ncommand = 3", "a command is a list of strings, such as [program, argument]"),
    ("[actions]\nbogus = 1", "unknown field `bogus`, expected `open_tab` or `resources`"),
    ("[actions]\nopen_tab = 3", "a command is a list of strings, such as [program, argument]"),
    (
        "[resources]\nbogus = 1",
        "unknown field `bogus`, expected one of `interval`, `sensor`, `show`, `display`, `gpu_sensor`, `gpu_metric`, `net_interface`, `disk_mounts`, `disk_interval`",
    ),
    ("[resources]\ninterval = \"fast\"", "invalid type: string \"…\", expected u64"),
    (
        "[resources]\ngraph = 20",
        "unknown field `graph`, expected one of `interval`, `sensor`, `show`, `display`, `gpu_sensor`, `gpu_metric`, `net_interface`, `disk_mounts`, `disk_interval`",
    ),
    ("[battery]\nbogus = 1", "unknown field `bogus`, expected one of `peripherals`, `coarse`, `warn`, `charge_limit`"),
    ("[battery]\nperipherals = 3", "wanted string or table"),
    ("[tray]\nbogus = 1", "unknown field `bogus`, expected `passive` or `icons`"),
    ("[tray]\ntooltips = false", "unknown field `tooltips`, expected `passive` or `icons`"),
    ("[media]\nbogus = 1", "unknown field `bogus`, expected `title_max` or `ignore`"),
    ("[media]\ntitle_max = -1", "invalid value: integer `-1`, expected u16"),
    ("[privacy]\nbogus = 1", "unknown field `bogus`, expected one of `ignore`, `dev_dir`, `proc_dir`"),
    ("[privacy]\nignore = 3", "invalid type: integer `3`, expected a sequence"),
    ("[failed]\nbogus = 1", "unknown field `bogus`, expected one of `user_units`, `subscribe`, `notify`"),
    ("[failed]\nuser_units = \"yes\"", "invalid type: string \"…\", expected a boolean"),
    (
        "[notifications]\nbogus = 1",
        "unknown field `bogus`, expected one of `timeout`, `timeout_min`, `timeout_max`, `max_visible`, `width`, `history`, `dnd_while_sharing`, `rules`",
    ),
    ("[notifications]\ntimeout = \"soon\"", "invalid type: string \"…\", expected u32"),
    ("[osd]\nbogus = 1", "unknown field `bogus`, expected one of `timeout_ms`, `width`, `margin`, `backlight`, `backlight_dir`, `kinds`"),
    ("[osd]\ntimeout_ms = -5", "invalid value: integer `-5`, expected u32"),
    ("[osd]\nwidth = 70000", "invalid value: integer `70000`, expected u16"),
    (
        "[quick]\nbogus = 1",
        "unknown field `bogus`, expected one of `glyph`, `step`, `keep_awake`, `night_light`, `lock`, `logout`, `reboot`, `poweroff`, `wifi_more`, `vpn_more`, `mixer`, `dnd_until`, `kbd_backlight`, `kbd_backlight_dir`, `airplane`, `rfkill_dir`",
    ),
    ("[quick]\nstep = 300", "invalid value: integer `300`, expected u8"),
    ("[power]\nbogus = 1", "unknown field `bogus`, expected one of `countdown`, `builtins`, `entry`"),
    ("[power]\ncountdown = 300", "invalid value: integer `300`, expected u8"),
    (
        "[timer]\nbogus = 1",
        "unknown field `bogus`, expected one of `countdown`, `work`, `short_break`, `long_break`, `rounds`, `sound`, `idle`, `proc_dir`",
    ),
    ("[timer]\ncountdown = \"soon\"", "invalid type: string \"…\", expected u32"),
    ("[keyboard]\nbogus = 1", "unknown field `bogus`, expected `short` or `show_mode`"),
    ("[keyboard]\nshort = 3", "invalid type: integer `3`, expected a boolean"),
    ("[clipboard]\nbogus = 1", "unknown field `bogus`, expected `enabled`"),
    ("[clipboard]\nenabled = \"yes\"", "invalid type: string \"…\", expected a boolean"),
    ("[displays]\nbogus = 1", "unknown field `bogus`, expected `auto` or `drm_dir`"),
    ("[displays]\nauto = \"yes\"", "invalid type: string \"…\", expected a boolean"),
    (
        "[hooks]\nbogus = 1",
        "unknown field `bogus`, expected one of `started`, `theme_mode`, `dnd`, `battery_charge`, `battery_level`, `power_profile`, `network`, `vpn`, `bluetooth`, `privacy`, `displays`, `shield`, `failed_units`",
    ),
    ("[hooks]\nstarted = 3", "a command is a list of strings, such as [program, argument]"),
    ("[shield]\nbogus = 1", "unknown field `bogus`, expected one of `flag`, `on`, `off`, `allow`, `blocked`, `on_text`, `off_text`"),
    ("[shield]\nflag = 3", "invalid type: integer `3`, expected a string"),
    ("[captures]\nbogus = 1", "unknown field `bogus`, expected one of `dir`, `annotate`, `ocr`, `record`, `pick_format`"),
    ("[captures]\ndir = 3", "invalid type: integer `3`, expected a string"),
    ("[network]\nbogus = 1", "unknown field `bogus`, expected `portal`"),
    ("[network]\nportal = \"firefox\"", "a command is a list of strings, such as [program, argument]"),
    ("[bindings]\nclock = 3", "invalid type: integer `3`, expected struct ButtonBindings"),
    (
        "[bindings.nonesuch]\nleft = \"x\"",
        "unknown variant `nonesuch`, expected one of `launcher`, `workspaces`, `window`, `keyboard`, `media`, `privacy`, `shield`, `failed`, `volume`, `network`, `vpn`, `bluetooth`, `battery`, `peripherals`, `resources`, `tray`, `notifications`, `osd`, `quick`, `displays`, `custom`, `timer`, `clock`, `power`",
    ),
    ("[bindings.clock]\nbogus = 1", "unknown field `bogus`, expected one of `left`, `middle`, `right`, `wheel_up`, `wheel_down`"),
    (
        "[osd]\nbogus = 1\n[clock]\nbogus = 1",
        "unknown field `bogus`, expected one of `format`, `date`, `calendar`, `week_numbers`, `center`, `zones`, `calendars`",
    ),
    (
        "[clock]\nbogus = 1\n[osd]\nbogus = 1",
        "unknown field `bogus`, expected one of `format`, `date`, `calendar`, `week_numbers`, `center`, `zones`, `calendars`",
    ),
    ("[font]\nsize = \"big\"\nbogus = 1", "unknown field `bogus`, expected one of `family`, `size`, `fallback`"),
    (
        "bogus = 1\n[font]\nsize = \"big\"",
        "unknown field `bogus`, expected one of `modules`, `height`, `font`, `clock`, `workspaces`, `actions`, `resources`, `battery`, `volume`, `bluetooth`, `tray`, `media`, `privacy`, `failed`, `notifications`, `osd`, `quick`, `power`, `timer`, `keyboard`, `clipboard`, `displays`, `hooks`, `shield`, `captures`, `auto`, `network`, `custom`, `bindings`, `tooltips`",
    ),
    ("[font]\nsize = \"big\"\n[clock]\nformat = 3", "invalid type: integer `3`, expected a string"),
    ("zzz = 1\n[font]\nsize = \"big\"", "invalid type: string \"…\", expected f32"),
];

#[test]
fn every_config_error_reads_as_before() {
    for (text, words) in WORDS {
        let e = BarConfig::from_text(text).unwrap_err();
        let (said, line) = e.rsplit_once(", line ").unwrap_or_else(|| panic!("{text:?} names no line: {e}"));
        assert!(line.parse::<usize>().is_ok_and(|n| n >= 1 && n <= text.lines().count()), "{text:?}: line {line}");
        assert_eq!(said, *words, "{text:?}");
    }
}
