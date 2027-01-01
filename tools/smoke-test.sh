#!/usr/bin/env bash
# Needs wine, xvfb and x86_64-w64-mingw32-gcc. Loads the DLL into a stand-in for the game under Wine, in three ways, and
# checks what it writes. Also runs the tests that need Windows.
set -euo pipefail
cd "$(dirname "$0")/.."
target=x86_64-pc-windows-gnu
out="target/$target/release"
dir=$(mktemp -d)
modes=(record off both)
# A minimal environment: some variables make Wine 9.0 abort before running anything.
clean=(env -i HOME="$HOME" PATH="$PATH" WINEDEBUG=-all)
stop() {
    for mode in "${modes[@]}" tests; do
        "${clean[@]}" WINEPREFIX="$dir/wine-$mode" wineserver -k 2>/dev/null || true
    done
    rm -rf "$dir"
}
trap stop EXIT

cargo dll
cargo build --release -p smoke-host --target "$target"
cargo test --no-run -q -p garageskips-game --target "$target"
jobs=()
for mode in "${modes[@]}"; do
    mkdir "$dir/$mode"
    cp "$out"/{ac6_garageskips.dll,smoke-host.exe} dist/ac6-garageskips.ini "$dir/$mode"
done
sed -i 's/^write_log = true/write_log = false/' "$dir/off/ac6-garageskips.ini"
# Only its name matters.
echo 'int nothing(void) { return 0; }' | x86_64-w64-mingw32-gcc -shared -x c - -o "$dir/both/ac6_roguelike.dll"
# Each has a display and a Wine of its own, so they can run side by side.
for mode in "${modes[@]}"; do
    (cd "$dir/$mode" && "${clean[@]}" WINEPREFIX="$dir/wine-$mode" timeout 120 xvfb-run -a wine smoke-host.exe "$mode") &
    jobs+=($!)
done
CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUNNER="${clean[*]} WINEPREFIX=$dir/wine-tests wine" \
    cargo test -q -p garageskips-game --target "$target" &
jobs+=($!)

status=0
fail() {
    echo "$*" >&2
    status=1
}
for job in "${jobs[@]}"; do wait "$job" || fail "a program failed"; done

log="$dir/record/ac6-garageskips.log"
cat "$log"
if grep -q PANIC "$log"; then fail "PANIC in the log"; fi
while IFS= read -r want; do
    grep -qF -- "$want" "$log" || fail "MISSING: $want"
done <<'WANT'
WARNING: this version of the game was not tested
RunWindow: +
menu steps: observed
windows: observed
commands: observed
--- ready
WINDOW 02_GotReward opened by step
WINDOW 02_GotReward closed by step
WINDOW 02_Equip opened by step
COMMAND 226 [2101030, 0]
COMMAND 1 [91000000, 0]
STEP 4d made by
objects 0, 02_GotReward step
02_GotReward
USERS of 02_GotReward: 1 at
WANT
# The start of the function that reads a mission's scenes and movies.
grep -qE '^[0-9a-f]+ 0fb641200fb65121' "$dir/record/ac6-garageskips.code.txt" || fail "MISSING: saved code"
[ -s "$dir/record/ac6-garageskips.objects.txt" ] || fail "MISSING: saved objects"
if compgen -G "$dir/off/*.log" > /dev/null; then fail "WRONG: a log, although it is turned off"; fi
grep -q 'does not work together with ac6-roguelike' "$dir/both/ac6-garageskips.log" || fail "MISSING: other mod found"
if grep -q 'observed' "$dir/both/ac6-garageskips.log"; then fail "WRONG: hooks next to ac6-roguelike"; fi
[ "$status" = 0 ] && echo "smoke test passed"
exit "$status"
