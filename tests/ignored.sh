#!/bin/sh
# Every `#[ignore]` suite of the workspace, one cargo line per test target, each in the isolated
# harness the target already uses (private buses, a disposable sway, a temporary XDG_RUNTIME_DIR),
# at `nice -n 19`, in release and on one thread where the target's own header requires it. Heavy:
# run it alone, never while the memory or cpu suites measure (docs/measurements.md).
#
#   tests/ignored.sh          run every target, stop at the first failure
#   tests/ignored.sh --list   print the targets and run nothing
#
# A new test target holding `#[ignore]` goes in the table below; the `ignored_suites_are_listed`
# rule of crates/core/alpheus-common/tests/durability.rs fails until it does.
#
# `lib` is the crate's unit tests. Its lines exist so that every target holding an `#[ignore]`
# test has a line; their filters pick tests that are inert here: `render_every_style_for_the_docs`
# (the bar's) and `render_the_tools_panel_for_review` (the launcher's) write images only when
# ALPHEUS_RENDER_DIR is set (the line unsets it, so a caller's shell cannot
# make it write), and `refused_mlock_child` is the child of its parent test. The `regenerate_the_*`
# tests are generators that need downloaded Unicode and CLDR files: they stay out of the filter.
# The kit's lib holds only those generators: its line runs `nerd_detection`, a plain test of the tables.
# `record_golden` (alpheus-ipc) rewrites fixtures only when ALPHEUS_RECORD_GOLDEN is set (unset too).
set -eu

cd "$(dirname "$0")/.."

# crate target mode threads features filter
#   mode      debug | release (the target's `require_release` refuses debug)
#   threads   1 for --test-threads=1, - for the default
#   features  a cargo feature the target needs, or -
#   filter    a test name filter, or -
table() {
	cat <<'TABLE'
alpheus-daemon appearance_private_bus debug - - -
alpheus-daemon bluetooth_private_bus debug - - -
alpheus-daemon calendar_locale debug - - -
alpheus-daemon charge_private_bus debug - - -
alpheus-daemon cpu release 1 - -
alpheus-daemon dbus_private_bus debug - - -
alpheus-daemon failed_private_bus debug - - -
alpheus-daemon headless_session debug 1 - -
alpheus-daemon headless_settings debug 1 - -
alpheus-guard-tests keyring_memory release 1 - -
alpheus-guard-tests keyring_prompt_headless debug - - -
alpheus-guard-tests pinentry_headless debug - - -
alpheus-guard-tests pinentry_memory release 1 - -
alpheus-guard-tests polkit_memory release 1 - -
alpheus-guard-tests polkit_private_bus debug - - -
alpheus-guard-tests polkit_prompt_headless debug - - -
alpheus-guard-tests site_shots debug - - -
alpheus-guard-tests wifi_qr_headless debug - - -
alpheus-guard-tests wifi_qr_memory release 1 - -
alpheus-daemon launch_memory release 1 - -
alpheus-daemon layer_golden debug 1 - -
alpheus-daemon media_private_bus debug - - -
alpheus-daemon memory release 1 - -
alpheus-daemon notifications_private_bus debug - - -
alpheus-daemon screencopy_headless debug - - -
alpheus-daemon session_lock_viewport debug - - -
alpheus-daemon soak release 1 - -
alpheus-daemon socket_goldens debug 1 - -
alpheus-daemon tray_private_bus debug - - -
alpheus-ipc golden debug - - -
alpheus-bar lib debug - - render_every_style_for_the_docs
alpheus-launcher lib debug - - render_the_tools_panel_for_review
alpheus-launcher-kit lib debug - - nerd_detection
alpheus-paint lib release - - bench_glyph_cache_eviction
alpheus-paint lib release - - bench_blit_against_blend
alpheus-sources lib release - - parsing_a_whole_graph_from_a_reader_or_from_a_slice
alpheus-keyring-prompt private_bus debug - - -
alpheus-lock acceptance release - fake-auth -
alpheus-lock headless_lock debug 1 fake-auth -
alpheus-lock memory release 1 fake-auth -
alpheus-lock lib debug - - refused_mlock_child
alpheus cpu release 1 - -
alpheus memory release 1 - -
TABLE
}

if [ "${1-}" = "--list" ]; then
	table | while read -r crate target _; do
		echo "$crate $target"
	done
	exit 0
fi

table | while read -r crate target mode threads features filter; do
	set -- -q
	[ "$mode" = release ] && set -- "$@" --release
	set -- "$@" -p "$crate"
	[ "$features" = - ] || set -- "$@" --features "$features"
	if [ "$target" = lib ]; then set -- "$@" --lib; else set -- "$@" --test "$target"; fi
	set -- "$@" --
	set -- "$@" --include-ignored
	[ "$threads" = 1 ] && set -- "$@" --test-threads=1
	[ "$filter" = - ] || set -- "$@" "$filter"
	echo "== $crate $target" >&2
	nice -n 19 env -u ALPHEUS_RENDER_DIR -u ALPHEUS_RECORD_GOLDEN nix develop -c cargo test "$@" </dev/null
done
