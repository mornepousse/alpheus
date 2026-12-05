#!/usr/bin/env bash
# The comparison of alpheus-keyring-prompt and alpheus-pinentry against gcr-prompter and
# pinentry-gnome3 (docs/measurements.md, "The keyring prompt and the pinentry").
#
# Everything runs in a disposable session under one `mktemp -d`: a headless sway, a private
# dbus-daemon, a throwaway gnome-keyring (its own HOME and keyring password) and a throwaway
# GNUPGHOME (a test key with a test passphrase). Nothing of the machine's own session is used: no
# Wayland display, bus, keyring or gpg-agent of it. Only the PIDs this script starts are killed.
#
# Each side answers two requests (the gcr side's are cancelled, see one()), six warm runs after one
# first run:
#   keyring  `secret-tool lookup` on the locked collection: gnome-keyring asks the system prompter
#            on the private bus (gcr-prompter, or alpheus-keyring-prompt), the test password is
#            typed into it with wtype, the lookup must return the stored value.
#   gpg      `gpg --clearsign` with the test key: gpg-agent starts its pinentry-program
#            (pinentry-gnome3, or alpheus-pinentry), the passphrase is typed, the signature must
#            verify.
# Per prompt process: highest PSS and VmHWM, highest thread count (sampled every 10 ms from the
# request until the keys are sent, at least 2 s with the card up), shared libraries mapped, time
# from the request to its first committed frame (WAYLAND_DEBUG=1 timestamps against
# $EPOCHREALTIME read just before the request), and the time the process takes to exit after the
# answer. The alpheus programs make themselves non-dumpable: they are started in a user namespace
# of their own (the uid mapped to itself, so the bus still authenticates them), which lets this
# script, the namespace's owner, read their /proc. gpg-agent puts its sockets where gnupg decides,
# a directory of their own under /run/user/<uid>/gnupg named after the throwaway GNUPGHOME: it is
# removed at the end (`gpgconf --remove-socketdir`), and no other agent's socket is touched.
#
# The store paths come from the environment (built elsewhere, `nix build .#alpheus-keyring-prompt
# .#alpheus-pinentry` and `nix build --inputs-from . nixpkgs#<tool>`, copied with `nix copy`):
#   KRX_KEYRING_PROMPT KRX_PINENTRY   the alpheus packages
#   KRX_SWAY                          sway-unwrapped (the wrapped sway starts a dbus-run-session)
#   KRX_DBUS KRX_GNOME_KEYRING KRX_GCR3 KRX_PINENTRY_GNOME3 KRX_GNUPG KRX_WTYPE KRX_LIBSECRET
#   KRX_UTIL_LINUX                    the tools (gcr_3 provides gcr-prompter)
# KRX_RUNS overrides the number of runs per series (default 7: one first run, six warm); KRX_SIDES
# and KRX_KINDS restrict the series; KRX_MONITOR=1 logs the private bus;
# KRX_GRIM=<grim's store path> takes a screenshot before and after the keys; KRX_KEEP=1 keeps the logs.
set -u
# A C locale: $EPOCHREALTIME then has a decimal point whatever the caller's language.
export LC_ALL=C
[[ $EPOCHREALTIME == *.* ]] || { echo "no EPOCHREALTIME" >&2; exit 2; }

runs=${KRX_RUNS:-7}
# Test secrets of the throwaway keyring and key.
keyring_pass=abcdefghijklmnopqrstuvwxyz0
gpg_pass=zyxwvutsrqponmlkjihgfedcba9

for v in KRX_KEYRING_PROMPT KRX_PINENTRY KRX_SWAY KRX_DBUS KRX_GNOME_KEYRING KRX_GCR3 \
    KRX_PINENTRY_GNOME3 KRX_GNUPG KRX_WTYPE KRX_LIBSECRET KRX_UTIL_LINUX; do
    [[ -d ${!v:-} ]] || { echo "missing $v" >&2; exit 2; }
done

# The marker: every long-lived process started here carries this directory in its command line.
D=$(mktemp -d /tmp/alpheus-krx.XXXXXX)
mkdir -p "$D"/{run,log,home,cache,config,data,services,bin,gnupg,out}
chmod 700 "$D" "$D/gnupg"
started=()

path="$KRX_SWAY/bin:$KRX_DBUS/bin:$KRX_GNOME_KEYRING/bin:$KRX_GNUPG/bin:$KRX_WTYPE/bin:$KRX_LIBSECRET/bin:$KRX_UTIL_LINUX/bin:/run/current-system/sw/bin"
# The environment of every child: nothing inherited from the caller.
base_env=(env -i "PATH=$path" "HOME=$D/home" "XDG_RUNTIME_DIR=$D/run" "XDG_CACHE_HOME=$D/cache"
    "XDG_CONFIG_HOME=$D/config" "XDG_DATA_HOME=$D/data" "LANG=C.UTF-8")

cleanup() {
    local pid
    [[ -n ${GPG_STARTED:-} ]] && "${session_env[@]}" gpgconf --homedir "$D/gnupg" --remove-socketdir 2>/dev/null
    for pid in "${started[@]}" $(cat "$D"/run/*.pids 2>/dev/null); do
        kill -TERM "$pid" 2>/dev/null
    done
    sleep 0.5
    for pid in "${started[@]}" $(cat "$D"/run/*.pids 2>/dev/null); do
        kill -KILL "$pid" 2>/dev/null
    done
    wait 2>/dev/null
    # The final check: nothing carrying the marker, and none of the prompts, is left.
    local left
    left=$(pgrep -f "$D" | grep -vx "$$")
    for pid in $(cat "$D"/run/*.pids 2>/dev/null); do [[ -d /proc/$pid ]] && left+=" $pid"; done
    if [[ -n ${left// /} ]]; then echo "LEFT: $left" >&2; else echo "nothing left"; fi
    [[ -n ${KRX_KEEP:-} ]] && echo "kept $D" || rm -rf "$D"
}
trap cleanup EXIT
trap 'exit 1' INT TERM

# --- the headless sway --------------------------------------------------------------------------
printf 'xwayland disable\n' > "$D/sway.conf"
"${base_env[@]}" WLR_BACKENDS=headless WLR_HEADLESS_OUTPUTS=1 WLR_LIBINPUT_NO_DEVICES=1 \
    WLR_RENDERER=pixman sway -c "$D/sway.conf" > "$D/log/sway" 2>&1 &
started+=($!)
for _ in $(seq 100); do
    wl=""
    for f in "$D"/run/wayland-*; do [[ -S $f ]] && wl=${f##*/}; done
    [[ -n $wl ]] && break
    sleep 0.05
done
[[ -n $wl ]] || { echo "sway did not start" >&2; exit 1; }

# --- the private bus, whose only services are the prompter wrapper ------------------------------
cat > "$D/bus.conf" <<EOF
<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
 "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig>
  <type>session</type>
  <listen>unix:path=$D/run/bus</listen>
  <auth>EXTERNAL</auth>
  <servicedir>$D/services</servicedir>
  <policy context="default">
    <allow send_destination="*" eavesdrop="true"/>
    <allow eavesdrop="true"/>
    <allow own="*"/>
  </policy>
</busconfig>
EOF
for name in SystemPrompter PrivatePrompter; do
    printf '[D-BUS Service]\nName=org.gnome.keyring.%s\nExec=%s/bin/prompter\n' "$name" "$D" \
        > "$D/services/org.gnome.keyring.$name.service"
done
session_env=("${base_env[@]}" "WAYLAND_DISPLAY=$wl" "DBUS_SESSION_BUS_ADDRESS=unix:path=$D/run/bus")
"${session_env[@]}" dbus-daemon --nofork --config-file="$D/bus.conf" > "$D/log/bus" 2>&1 &
started+=($!)
for _ in $(seq 100); do [[ -S $D/run/bus ]] && break; sleep 0.05; done

# The wrappers: they record their PID (exec keeps it), send stderr to the run's log, and start the
# side's program, the alpheus ones in a user namespace of their own. $D/side and $D/n are set
# before each request.
cat > "$D/bin/prompter" <<EOF
#!/bin/sh
read side < "$D/side"; read n < "$D/n"
echo \$\$ >> "$D/run/prompter.pids"; echo \$\$ > "$D/run/prompter.\$n"
exec 2> "$D/log/prompter.\$n"
export WAYLAND_DEBUG=1
if [ "\$side" = alpheus ]; then
    exec unshare --user --map-current-user -- "$KRX_KEYRING_PROMPT/bin/alpheus-keyring-prompt"
fi
exec "$KRX_GCR3/libexec/gcr-prompter"
EOF
cat > "$D/bin/pinentry" <<EOF
#!/bin/sh
read side < "$D/side"; read n < "$D/n"
echo \$\$ >> "$D/run/pinentry.pids"; echo \$\$ > "$D/run/pinentry.\$n"
exec 2> "$D/log/pinentry.\$n"
export WAYLAND_DEBUG=1
if [ "\$side" = alpheus ]; then
    exec unshare --user --map-current-user -- "$KRX_PINENTRY/bin/alpheus-pinentry" "\$@"
fi
exec "$KRX_PINENTRY_GNOME3/bin/pinentry-gnome3" "\$@"
EOF
chmod +x "$D/bin/prompter" "$D/bin/pinentry"
echo gcr > "$D/side"; echo setup > "$D/n"

# --- the throwaway keyring: a login collection with one item, then locked -----------------------
printf '%s' "$keyring_pass" | "${session_env[@]}" gnome-keyring-daemon --foreground \
    --components=secrets --unlock --control-directory="$D/run/keyring" > "$D/log/keyring" 2>&1 &
started+=($!)
for _ in $(seq 100); do
    "${session_env[@]}" dbus-send --session --print-reply --dest=org.freedesktop.DBus / \
        org.freedesktop.DBus.NameHasOwner string:org.freedesktop.secrets 2>/dev/null \
        | grep -q true && break
    sleep 0.05
done
printf 'stored-value' | "${session_env[@]}" secret-tool store --label=krx alpheus krx \
    || { echo "could not store the test item" >&2; exit 1; }

# --- the throwaway GNUPGHOME: a test key, a pinentry wrapper, no cache --------------------------
cat > "$D/gnupg/gpg-agent.conf" <<EOF
pinentry-program $D/bin/pinentry
default-cache-ttl 0
max-cache-ttl 0
no-allow-external-cache
allow-loopback-pinentry
EOF
gpg_env=("${session_env[@]}" "GNUPGHOME=$D/gnupg")
"${gpg_env[@]}" gpg-agent --homedir "$D/gnupg" --daemon --no-detach > "$D/log/agent" 2>&1 &
GPG_STARTED=1
sleep 0.5
# gpg-agent forks even with --no-detach: its PID is asked of it.
agent=$("${gpg_env[@]}" gpg-connect-agent 'getinfo pid' /bye | awk '$1 == "D" {print $2}')
[[ -n $agent ]] && started+=("$agent")
"${gpg_env[@]}" gpg --batch --pinentry-mode loopback --passphrase "$gpg_pass" \
    --quick-gen-key 'alpheus test <test@example.invalid>' ed25519 sign never > /dev/null 2>&1 \
    || { echo "could not make the test key" >&2; exit 1; }

# --- sampling ------------------------------------------------------------------------------------
mkfifo "$D/tick"
exec 9<> "$D/tick"
declare -A pss hwm threads
# Reads one sample of a process with bash builtins only (no fork every 10 ms).
sample() {
    local pid=$1 k v _
    while read -r k v _; do
        [[ $k == Pss: ]] && (( v > ${pss[$pid]:-0} )) && pss[$pid]=$v
    done < "/proc/$pid/smaps_rollup" 2>/dev/null
    while read -r k v _; do
        [[ $k == VmHWM: ]] && (( v > ${hwm[$pid]:-0} )) && hwm[$pid]=$v
        [[ $k == Threads: ]] && (( v > ${threads[$pid]:-0} )) && threads[$pid]=$v
    done < "/proc/$pid/status" 2>/dev/null
}
libs() { awk '$6 ~ /\.so/ {print $6}' "/proc/$1/maps" 2>/dev/null | sort -u | wc -l; }
# The first committed frame in a WAYLAND_DEBUG log, then the first line (the connection), in ms after
# t0 (µs since the epoch): the first commit following an attach of a buffer. Two clocks are printed:
# libwayland 1.24 shows the UTC time of day as [HH:MM:SS.µs]; wayland-rs, like older libwayland,
# shows µs since the epoch truncated to 32 bits as [ms.µs].
frame_ms() {
    awk -v t0="$2" 'BEGIN { m32 = 4294967296; day = 86400000000 }
        match($0, /^\[[0-9]+:[0-9]+:[0-9]+\.[0-9]+\]/) {
            split(substr($0, 2, RLENGTH - 2), a, /[:.]/)
            us = ((a[1] * 60 + a[2]) * 60 + a[3]) * 1000000 + a[4]; m = day }
        match($0, /^\[ *[0-9]+\.[0-9]+\]/) {
            split(substr($0, 2, RLENGTH - 2), a, ".")
            us = a[1] * 1000 + a[2]; m = m32 }
        us == "" { next }
        first == "" { first = us }
        /-> wl_surface[@#][0-9]+\.attach\(wl_buffer[@#]/ { att = 1 }
        att && /-> wl_surface[@#][0-9]+\.commit\(\)/ {
            t = t0 % m; d = (us - t + m) % m; c = (first - t + m) % m
            printf "%.1f %.1f", d / 1000, c / 1000; found = 1; exit }
        END { if (!found) printf "- -" }' "$1"
}
has_frame() { grep -q 'attach(wl_buffer' "$1" 2>/dev/null; }

secrets() { "${session_env[@]}" dbus-send --session --print-reply --dest=org.freedesktop.secrets "$@"; }
login=/org/freedesktop/secrets/collection/login
locked() {
    secrets "$login" org.freedesktop.DBus.Properties.Get string:org.freedesktop.Secret.Collection \
        string:Locked 2>/dev/null | grep -q 'boolean true'
}

# One request: $1 side (gcr|alpheus), $2 kind (keyring|gpg), $3 run number.
#
# The keyring request is `secret-tool lookup` on the locked collection: gnome-keyring asks the
# system prompter on the private bus. The alpheus side's answer is the test password typed into
# the card: the lookup must return the stored item. The gpg request is
# `gpg --clearsign`; the alpheus side's answer is the test passphrase, and the signature must verify.
#
# gcr-prompter is not answered: GTK 3 takes the text typed through wtype's virtual keyboard but
# ignores its Return, Escape and BackSpace (tried with Return on its default keycode, a second
# keyboard, and either IM module). Its requests are cancelled instead, as a user closing the dialog
# would: pinentry-gnome3 (a PID this script's wrapper started) is stopped, which closes its prompt
# (gcr-prompter then exits by itself); for the keyring, the prompter itself is stopped, as nothing
# else closes that dialog (gnome-keyring keeps it up when its client goes, and a Dismiss must come
# from the client's own connection). Its exit time is therefore read on the gpg runs only.
one() {
    local side=$1 kind=$2 i=$3 n="$1-$2-$3" t0 client ok pid drawer p log start pass rc=0
    echo "$side" > "$D/side"; echo "$n" > "$D/n"
    pss=(); hwm=(); threads=()
    if [[ $kind == keyring ]]; then
        secrets /org/freedesktop/secrets org.freedesktop.Secret.Service.Lock array:objpath:$login > /dev/null
        locked || { echo "RUN side=$side kind=$kind run=$i result=FAILED (not locked)"; return; }
        t0=${EPOCHREALTIME/./}
        "${session_env[@]}" secret-tool lookup alpheus krx > "$D/out/$n" 2> "$D/log/client.$n" &
        pass=$keyring_pass
    else
        t0=${EPOCHREALTIME/./}
        echo payload | "${gpg_env[@]}" gpg --pinentry-mode ask -u test@example.invalid --clearsign \
            > "$D/out/$n" 2> "$D/log/client.$n" &
        pass=$gpg_pass
    fi
    client=$!
    # Who draws: the prompter for the keyring, and for pinentry-gnome3 (it asks the prompter over
    # the bus); alpheus-pinentry draws itself.
    if [[ $kind == gpg && $side == alpheus ]]; then drawer=pinentry; else drawer=prompter; fi
    log="$D/log/$drawer.$n"
    # Samples from the request until the card has been up for 2 s (at most 20 s).
    start=${EPOCHREALTIME/./}; local up="" now
    while :; do
        for p in prompter pinentry; do
            [[ -s $D/run/$p.$n ]] && { read -r pid < "$D/run/$p.$n"; sample "$pid"; }
        done
        now=${EPOCHREALTIME/./}
        if [[ -z $up ]] && has_frame "$log"; then up=$now; fi
        [[ -n $up ]] && (( now - up >= 2000000 )) && break
        (( now - start > 20000000 )) && break
        read -t 0.01 -u 9 _
    done
    local lib_line=""
    for p in prompter pinentry; do
        [[ -s $D/run/$p.$n ]] || continue
        read -r pid < "$D/run/$p.$n"
        lib_line+=" $p:pid=$pid,pss=${pss[$pid]:-0},hwm=${hwm[$pid]:-0},threads=${threads[$pid]:-0},libs=$(libs "$pid")"
    done
    [[ -n ${KRX_GRIM:-} ]] && "${session_env[@]}" "$KRX_GRIM/bin/grim" "$D/out/$n.before.png"
    local waited=0
    if [[ $side == alpheus ]]; then
        # One typing keyboard for the whole answer, Return included: the headless seat has no
        # keyboard (no libinput device) until wtype adds one, so it waits 300 ms for the prompt to
        # bind it first, and keeps it 500 ms after the last key.
        "${session_env[@]}" wtype -s 300 "$pass" -k Return -s 500
        [[ -n ${KRX_GRIM:-} ]] && { read -t 0.5 -u 9 _; "${session_env[@]}" "$KRX_GRIM/bin/grim" "$D/out/$n.after.png"; }
        if [[ $kind == keyring ]]; then
            :
        fi
        # A client still waiting after 30 s has lost its prompt: it is ours, it is stopped.
        while kill -0 "$client" 2>/dev/null && (( waited < 300 )); do read -t 0.1 -u 9 _; ((waited++)); done
        kill -0 "$client" 2>/dev/null && kill -TERM "$client"
        wait "$client"; rc=$?
        if [[ $kind == keyring ]]; then
            [[ $rc == 0 && $(cat "$D/out/$n") == stored-value ]] && ok=ok || ok=FAILED
        else
            [[ $rc == 0 ]] && "${gpg_env[@]}" gpg --verify "$D/out/$n" 2>/dev/null && ok=ok || ok=FAILED
        fi
    else
        if [[ $kind == keyring ]]; then
            [[ -s $D/run/prompter.$n ]] && { read -r pid < "$D/run/prompter.$n"; kill -TERM "$pid"; }
            wait "$client"
        else
            [[ -s $D/run/pinentry.$n ]] && { read -r pid < "$D/run/pinentry.$n"; kill -TERM "$pid"; }
            while kill -0 "$client" 2>/dev/null && (( waited < 300 )); do read -t 0.1 -u 9 _; ((waited++)); done
            kill -0 "$client" 2>/dev/null && kill -TERM "$client"
            wait "$client"
        fi
        ok=cancelled
    fi
    # How long each prompt process takes to go once answered (at most 30 s); one still there is
    # ours (started through a wrapper) and is stopped, so that each run starts its own.
    local exits=""
    for p in prompter pinentry; do
        [[ -s $D/run/$p.$n ]] || continue
        read -r pid < "$D/run/$p.$n"
        local gone=0
        while [[ -d /proc/$pid ]] && (( gone < 300 )); do read -t 0.1 -u 9 _; ((gone++)); done
        if [[ -d /proc/$pid ]]; then
            exits+=" $p:stays"; kill -TERM "$pid"
            while [[ -d /proc/$pid ]]; do read -t 0.1 -u 9 _; done
        else
            exits+=" $p:gone=$(( gone / 10 )).$(( gone % 10 ))s"
        fi
    done
    echo "RUN side=$side kind=$kind run=$i result=$ok frame_ms,connect_ms=$(frame_ms "$log" "$t0" | tr ' ' ,)$lib_line$exits"
}

[[ -n ${KRX_MONITOR:-} ]] && { "${session_env[@]}" dbus-monitor > "$D/log/monitor" 2>&1 & started+=($!); }
for side in ${KRX_SIDES:-gcr alpheus}; do
    for kind in ${KRX_KINDS:-keyring gpg}; do
        for i in $(seq 0 $((runs - 1))); do one "$side" "$kind" "$i"; done
    done
done
