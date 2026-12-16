#!/bin/sh
# Checks `--print-voices` of the two TTS wrappers against a fake Hugging Face cache in a private
# temporary folder: nothing is read from the real cache, no engine is imported. Run it by hand
# (`sh contrib/tests/print_voices.sh`); the flake does not run contrib/.
set -eu

here=$(cd "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

fail() {
    echo "print_voices: $1" >&2
    exit 1
}

# What a wrapper prints for a cache, as one string; its exit status must be 0.
voices() {
    python3 -I "$here/$1" --print-voices --cache "$2" ${3:+--language "$3"} || fail "$1 exited non-zero"
}

# Kyutai: two embeddings and some strays.
k="$tmp/kyutai/models--kyutai--tts-voices/snapshots/abc123"
mkdir -p "$k/voices" "$k/other"
: > "$k/voices/alpha.wav.deadbeef@240.safetensors"
: > "$k/other/beta.wav.cafe0123@240.safetensors"
: > "$k/README.md"
: > "$k/voices/notes.txt"
: > "$k/voices/gamma.safetensors"
want='{ name = "alpha", value = "voices/alpha.wav" },
{ name = "beta", value = "other/beta.wav" },'
got=$(voices kyutai-tts-lines "$tmp/kyutai")
[ "$got" = "$want" ] || fail "kyutai: got <$got>"

# An empty cache prints nothing and exits 0; so does a cache that has no such repository.
mkdir -p "$tmp/empty"
[ -z "$(voices kyutai-tts-lines "$tmp/empty")" ] || fail "kyutai: an empty cache printed something"
[ -z "$(voices pocket-tts-lines "$tmp/empty")" ] || fail "pocket: an empty cache printed something"

# Pocket: the short names of the language asked for, when their file is cached.
p="$tmp/pocket/models--kyutai--pocket-tts-without-voice-cloning/snapshots/abc123/languages"
mkdir -p "$p/french_24l/embeddings" "$p/english/embeddings"
: > "$p/french_24l/embeddings/alpha.safetensors"
: > "$p/french_24l/embeddings/beta.safetensors"
: > "$p/french_24l/model.safetensors"
: > "$p/english/embeddings/gamma.safetensors"
want='{ name = "alpha", value = "alpha" },
{ name = "beta", value = "beta" },'
got=$(voices pocket-tts-lines "$tmp/pocket")
[ "$got" = "$want" ] || fail "pocket: got <$got>"
got=$(voices pocket-tts-lines "$tmp/pocket" english)
[ "$got" = '{ name = "gamma", value = "gamma" },' ] || fail "pocket english: got <$got>"

# It never needs --dir, and a reading still does.
if python3 -I "$here/kyutai-tts-lines" >/dev/null 2>&1; then
    fail "a reading without --dir ran"
fi
echo "print_voices: ok"
