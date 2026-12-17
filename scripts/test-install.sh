#!/bin/sh
# Exercises web/install.sh against a locally served fake release.
# Needs python3, tar, xz. Uses a throwaway HOME; installs nothing outside it.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
installer="$here/../web/install.sh"
work=$(mktemp -d)
server_pid=
cleanup() {
    [ -z "$server_pid" ] || kill "$server_pid" 2>/dev/null || true
    rm -rf "$work"
}
trap cleanup EXIT

fail() { printf 'FAIL: %s\n' "$*" >&2; exit 1; }
pass() { printf 'ok:   %s\n' "$*"; }

target=$(HOME="$work" sh "$installer" --dry-run | sed -n 's/^target: *//p')
[ -n "$target" ] || fail "could not detect target"

mkrelease() {
    # mkrelease <dir> <marker>
    rel="$work/$1"
    mkdir -p "$rel/stage/phtt-$target"
    cat >"$rel/stage/phtt-$target/phtt" <<EOF
#!/bin/sh
echo "phtt stub $2 args: \$*"
EOF
    chmod 755 "$rel/stage/phtt-$target/phtt"
    tar -C "$rel/stage" -cf - "phtt-$target" | xz -c >"$rel/phtt-$target.tar.xz"
    (cd "$rel" && sha256sum "phtt-$target.tar.xz" >"phtt-$target.tar.xz.sha256")
    rm -rf "$rel/stage"
}

mkrelease latest latest
mkrelease pinned v9.9.9
mkrelease bad bad
printf '%064d  phtt-%s.tar.xz\n' 0 "$target" >"$work/bad/phtt-$target.tar.xz.sha256"

port=$(python3 -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1",0)); print(s.getsockname()[1])')
(cd "$work" && python3 -m http.server "$port" --bind 127.0.0.1 >/dev/null 2>&1) &
server_pid=$!
sleep 1
base="http://127.0.0.1:$port"

run() {
    # run <release dir> <args...>, fresh HOME each time
    rel=$1
    shift
    rm -rf "${work:?}/home"
    mkdir -p "$work/home"
    HOME="$work/home" PATH="$work/home/.local/bin:$PATH" PHTT_RELEASE_BASE="$base/$rel" sh "$installer" "$@"
}

out=$(run latest --no-setup 2>&1) || fail "success run: $out"
[ -x "$work/home/.local/bin/phtt" ] || fail "binary not installed"
printf '%s' "$out" | grep -q 'Checksum verified' || fail "no checksum message"
pass "install with checksum"

out=$(run bad --no-setup 2>&1) && fail "mismatch was accepted"
printf '%s' "$out" | grep -q 'checksum mismatch' || fail "mismatch message missing: $out"
[ ! -e "$work/home/.local/bin/phtt" ] || fail "binary installed despite mismatch"
pass "checksum mismatch refused"

out=$(run latest --dry-run 2>&1) || fail "dry run: $out"
[ ! -e "$work/home/.local" ] || fail "dry run changed the filesystem"
printf '%s' "$out" | grep -q "$target" || fail "dry run output lacks target"
pass "dry run"

out=$(HOME="$work/home" sh "$installer" --version 9.9.9 --dry-run) || fail "version dry run"
printf '%s' "$out" | grep -q 'releases/download/v9.9.9/' || fail "pin url wrong: $out"
out=$(run pinned --version v9.9.9 --no-setup 2>&1) || fail "pinned install: $out"
pass "version pin"

out=$(run latest --no-setup 2>&1)
printf '%s' "$out" | grep -q 'not on your PATH' && fail "unexpected PATH warning (PATH includes dir)" || true
rm -rf "${work:?}/home"; mkdir -p "$work/home"
out=$(HOME="$work/home" PHTT_RELEASE_BASE="$base/latest" sh "$installer" --no-setup 2>&1)
printf '%s' "$out" | grep -q 'not on your PATH' || fail "missing PATH warning: $out"
printf '%s' "$out" | grep -q 'export PATH=' || fail "PATH fix line missing"
pass "PATH warning"

rm -rf "${work:?}/home"; mkdir -p "$work/home"
HOME="$work/home" SHELL=/bin/sh PHTT_RELEASE_BASE="$base/latest" sh "$installer" --no-setup --modify-path >/dev/null 2>&1
grep -q '.local/bin' "$work/home/.profile" || fail "--modify-path did not write profile"
HOME="$work/home" SHELL=/bin/sh PHTT_RELEASE_BASE="$base/latest" sh "$installer" --no-setup --modify-path >/dev/null 2>&1
[ "$(grep -c 'export PATH' "$work/home/.profile")" = 1 ] || fail "--modify-path not idempotent"
pass "--modify-path idempotent"

rm -rf "${work:?}/home"; mkdir -p "$work/home"
out=$(cat "$installer" | HOME="$work/home" PHTT_RELEASE_BASE="$base/latest" sh -s -- --no-setup 2>&1) || fail "piped run: $out"
[ -x "$work/home/.local/bin/phtt" ] || fail "piped run did not install"
pass "piped execution"

rm -rf "${work:?}/home"; mkdir -p "$work/home"
out=$(HOME="$work/home" PHTT_RELEASE_BASE="$base/latest" setsid sh -c 'cat "$1" | sh -s -- -- --yes --backfill 30d' _ "$installer" 2>&1 </dev/null) || fail "forward run: $out"
printf '%s' "$out" | grep -q 'args: setup --yes --backfill 30d' || fail "setup args not forwarded: $out"
pass "setup args forwarded"

lines=$(wc -l <"$installer")
for cut in 30 120 $((lines - 2)) $((lines - 1)); do
    rm -rf "${work:?}/home"; mkdir -p "$work/home"
    head -n "$cut" "$installer" | HOME="$work/home" PHTT_RELEASE_BASE="$base/latest" sh -s -- --no-setup >/dev/null 2>&1 || true
    [ ! -e "$work/home/.local" ] || fail "truncated script (first $cut lines) installed something"
done
pass "truncated download executes nothing"

printf 'all installer checks passed\n'
