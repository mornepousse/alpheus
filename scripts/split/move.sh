#!/usr/bin/env bash
# scripts/split/move.sh <crate> <rewrite.map> <path>...
# scripts/split/move.sh <crate> <rewrite.map> <feature path>:<path>...
#
# One scripted move of split-in-place §d.1: `git mv` of each top-level module of the daemon's
# `src/` (`log.rs`, `config/`) into `crates/<crate>/src/`, its `mod` line moved from the daemon's
# `lib.rs` to the crate's, then every `old => new` line of the map, and of the maps of earlier
# moves (`scripts/split/maps/`), rewritten (`rewrite.pl`), the manifests' dependencies added, and
# `cargo fmt` and `cargo check`. A move that `cargo check` refuses is a knot, not a pure move:
# reset it and hand it to an agent with the compiler's first errors.
#
# `<feature path>:<path>` moves a module from inside a feature (`features/tools/config:tools`): the
# `mod` line of its parent becomes a `use` of the crate's module under the same name and with the
# same visibility, so every path through the feature still holds. Inside the crate the module's old
# path (`crate::features::tools::config`) becomes its new one (`crate::tools`): `rewrite.pl` leaves
# a `crate::` path alone in the crate it points to.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

crate=$1; map=$2; shift 2
daemon=crates/alpheus-daemon
test -z "$(git status --porcelain)" || { echo "move: the tree is not clean" >&2; exit 1; }
test -f "crates/$crate/Cargo.toml" || { echo "move: run new-crate.sh $crate first" >&2; exit 1; }

# <path>: git mv, and the `mod` line from the daemon's lib.rs to the crate's. A module that the
# integration tests name (`alpheus_daemon::clock`) keeps that path as a `pub use` in lib.rs, as
# `alpheus_surface`'s modules did: a base test's text is never rewritten.
move_module() {
    local p=$1 name mod
    name=$(basename "$p" .rs)
    mod="^(pub(\([a-z]+\))? )?mod $name;$"
    git mv "$daemon/src/$p" "crates/$crate/src/$p"
    grep -qE "$mod" "$daemon/src/lib.rs" || { echo "move: no mod $name in lib.rs" >&2; exit 1; }
    if grep -rqE "\balpheus_daemon::$name\b" crates/*/tests; then
        sed -i -E "s/$mod/pub use ${crate//-/_}::$name;/" "$daemon/src/lib.rs"
    else
        sed -i -E "/$mod/d" "$daemon/src/lib.rs"
    fi
    printf 'pub mod %s;\n' "$name" >> "crates/$crate/src/lib.rs"
}

# <from>:<to>: git mv, and the parent's `mod` line becomes `use <crate>::<to> as <name>;`.
move_sub() {
    local from=${1%%:*} to=${1##*:} name new parent mod
    name=$(basename "$from" .rs); new=$(basename "$to" .rs)
    parent="$daemon/src/$(dirname "$from")/mod.rs"
    mod="^((pub(\([a-z]+\))? )?)mod $name;$"
    git mv "$daemon/src/$from" "crates/$crate/src/$to"
    grep -qE "$mod" "$parent" || { echo "move: no mod $name in $parent" >&2; exit 1; }
    sed -i -E "s/$mod/\1use ${crate//-/_}::$new as $name;/" "$parent"
    printf 'pub mod %s;\n' "$new" >> "crates/$crate/src/lib.rs"
    subs+=("crate::$(echo "${from%.rs}" | sed 's#/#::#g')=crate::$new")
}

own_paths() { # each moved feature module's old path, in the crate's own files, is its new one
    local s
    for s in "${subs[@]}"; do
        find "crates/$crate/src" -name '*.rs' -exec perl -pi -e "s/(?<![\\\$\\w])\\Q${s%%=*}\\E(?!\\w)/${s##*=}/g" {} +
    done
}

split_crates() { # the crates the split created: every crate named on the right of a map
    cat scripts/split/maps/*.map | sed -n -E 's/.*=> *(alpheus_[a-z_]+)::.*/\1/p' | sort -u | tr _ -
}

add_deps() { # every split crate a crate's code names becomes its dependency
    local c d
    for c in alpheus-daemon $(split_crates); do
        for d in $(split_crates); do
            [ "$c" = "$d" ] && continue
            grep -rqE "\b${d//-/_}::" "crates/$c/src" "crates/$c/tests" 2>/dev/null || continue
            grep -qE "^$d(\.workspace| =)" "crates/$c/Cargo.toml" && continue
            sed -i "/^\[dependencies\]/a $d.workspace = true" "crates/$c/Cargo.toml"
        done
    done
}

subs=()
for p in "$@"; do
    case $p in *:*) move_sub "$p" ;; *) move_module "$p" ;; esac
done
cp "$map" "scripts/split/maps/$(printf '%02d' "$(ls scripts/split/maps | wc -l)")-$crate-$(basename "${1##*:}" .rs).map"
for c in alpheus-daemon $(split_crates); do
    perl scripts/split/rewrite.pl "${c//-/_}" scripts/split/maps/*.map -- $(find "crates/$c/src" "crates/$c/tests" -name '*.rs' 2>/dev/null)
done
own_paths
add_deps
cargo fmt --all
log=$(mktemp)
status=0
cargo check --workspace --all-targets -q --message-format=short > "$log" 2>&1 || status=$?
grep -E '^[^ ]+: (error|warning)' "$log" | head -40 || true
rm -f "$log"
exit "$status"
