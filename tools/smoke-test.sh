#!/usr/bin/env bash
# Needs wine, xvfb and x86_64-w64-mingw32-gcc. Loads the DLL into a stand-in for the game under Wine, in several ways, and
# checks what it writes. With ROGUELIKE_DLL set to a build of ac6-roguelike, one way is next to that.
# Also runs the tests that need Windows.
set -euo pipefail
cd "$(dirname "$0")/.."
target=x86_64-pc-windows-gnu
out="target/$target/release"
dir=$(mktemp -d)
modes=(record release off none)
if [ -n "${ROGUELIKE_DLL:-}" ]; then
    modes+=(both)
fi
# A minimal environment: some variables make Wine 9.0 abort before running anything.
clean=(env -i HOME="$HOME" PATH="$PATH" WINEDEBUG=-all)
stop() {
    for mode in "${modes[@]}" tests; do
        "${clean[@]}" WINEPREFIX="$dir/wine-$mode" wineserver -k 2>/dev/null || true
    done
    rm -rf "$dir"
}
trap stop EXIT

# A build for players, and the one for development, which records.
cargo dll --no-default-features
mkdir "$dir/players"
cp "$out/ac6_garageskips.dll" "$dir/players"
cargo dll
cargo build --release -p smoke-host --target "$target"
cargo test --no-run -q -p garageskips-game --features recorder --target "$target"
jobs=()
for mode in "${modes[@]}"; do
    mkdir "$dir/$mode"
    cp "$out"/{ac6_garageskips.dll,smoke-host.exe} dist/ac6-garageskips.ini "$dir/$mode"
done
cp "$dir/players/ac6_garageskips.dll" "$dir/release"
sed -i 's/^write_log = true/write_log = false/' "$dir/off/ac6-garageskips.ini"
sed -i 's/^disable_\(.*\) = true/disable_\1 = false/' "$dir/none/ac6-garageskips.ini"
if [ -n "${ROGUELIKE_DLL:-}" ]; then
    cp "$ROGUELIKE_DLL" "$dir/both/ac6_roguelike.dll"
fi
# Each has a display and a Wine of its own, so they can run side by side.
for mode in "${modes[@]}"; do
    (cd "$dir/$mode" && "${clean[@]}" WINEPREFIX="$dir/wine-$mode" timeout 120 xvfb-run -a wine smoke-host.exe "$mode") &
    jobs+=($!)
done
CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUNNER="${clean[*]} WINEPREFIX=$dir/wine-tests wine" \
    cargo test -q -p garageskips-game --features recorder --target "$target" &
jobs+=($!)

status=0
fail() {
    echo "$*" >&2
    status=1
}
for job in "${jobs[@]}"; do wait "$job" || fail "a program failed"; done

# Checks that a log has each of the lines on standard input.
expect() {
    cat "$1"
    if grep -q PANIC "$1"; then fail "PANIC in $1"; fi
    while IFS= read -r want; do
        grep -qF -- "$want" "$1" || fail "MISSING in $1: $want"
    done
}
installed='RunWindow: +
ScenePlayer: +
SkipScene: +
SetFade: +
StopMovie: +
Sound: +
SetVolume: +
SceneWait: +
windows: followed
--- ready'
hooked="$installed"'
commands: followed
WINDOW 02_GotReward opened by step
WINDOW 02_GotReward closed by step
WINDOW 02_Equip opened by step
WINDOW 01_Movie opened by step
COMMAND 226 [2101030, 0]
COMMAND 1 [91000000, 0]'
hidden='HIDDEN 02_Tutorial_Modal UnlockMessage(2103000)
HIDDEN 02_Tutorial_Modal Tutorial(2001100)
HIDDEN 02_Tutorial_Toast Tutorial(1500001)
HIDDEN 01_MovieForBriefing Briefing
STOPPED the movie of a hidden window
HIDDEN 02_GotReward Blueprint
HIDDEN 02_GotReward Emblem
HIDDEN 02_GotReward OstChips
HIDDEN 02_GotReward LoghuntRank
HIDDEN 02_ArchiveDialog DataLog
SCENE 200010 in mission None: Some(Startup)
SKIPPED scene 200010 before it appeared
SCENE 200010 is over
SKIPPED scene 200012 before it appeared
volume: followed
SOUND turned on early, some of it was held back: true
SKIPPED scene 200011
SCENE 210001 in mission None: Some(Shared)
SKIPPED scene 210001 before it appeared
SCENE 10000010 in mission None: None'
expect "$dir/record/ac6-garageskips.log" <<WANT
$hooked
WARNING: this version of the game was not tested
menu steps: followed
$hidden
STEP 4d made by
objects 0, 02_GotReward step
02_GotReward
USERS of 02_GotReward: 1 at
WANT
expect "$dir/none/ac6-garageskips.log" <<< "$hooked"
expect "$dir/release/ac6-garageskips.log" <<WANT
$installed
$hidden
WANT
if compgen -G "$dir/release/*.txt" > /dev/null || grep -qE 'WINDOW|COMMAND' "$dir/release/ac6-garageskips.log"; then
    fail "WRONG: the build for players records the game"
fi
if grep -qE 'HIDDEN|SKIPPED|STOPPED|SOUND|volume: followed' "$dir/none/ac6-garageskips.log"; then fail "WRONG: hides windows, although it is turned off"; fi
[ -s "$dir/record/ac6-garageskips.code.txt" ] || fail "MISSING: saved code"
[ -s "$dir/record/ac6-garageskips.objects.txt" ] || fail "MISSING: saved objects"
if compgen -G "$dir/off/*.log" > /dev/null; then fail "WRONG: a log, although it is turned off"; fi
if [ -n "${ROGUELIKE_DLL:-}" ]; then
    expect "$dir/both/ac6-garageskips.log" <<WANT
$hooked
$hidden
ac6-roguelike is ready, adding to its changes
WANT
    # Its hooks have to be there too. The build for players only reports what went wrong.
    other="$dir/both/ac6-roguelike.log"
    expect "$other" <<'WANT'
--- ready
WANT
    if grep -E 'ERROR: (popup|fixed parts|GiveFixedPart)|was undone' "$other"; then fail "WRONG: ac6-roguelike failed"; fi
    # Its build for developers logs the commands that still get to it.
    if grep -q 'developer build' "$other" && ! grep -q 'COMMAND' "$other"; then fail "MISSING: commands in ac6-roguelike"; fi
else
    echo "not tested next to ac6-roguelike: ROGUELIKE_DLL is not set"
fi
[ "$status" = 0 ] && echo "smoke test passed"
exit "$status"
