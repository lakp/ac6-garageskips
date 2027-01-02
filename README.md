# ac6-garageskips

A mod for Armored Core VI: Fires of Rubicon that is to hide what interrupts you between missions: garage dialogue, unlock messages,
tutorials, mission briefings that start by themselves, and the large popups for emblems and blueprints.

**Version 0.1 is a test version. It only records what the game does, and hides nothing yet.** The recordings are needed to build the
settings.

Made for App Ver. 90, Regulation Ver. 1.09.1. It is a DLL loaded by [me3](https://github.com/garyttierney/me3), for Windows or for Proton on
Linux.

## Installing

1. Install [me3](https://github.com/garyttierney/me3).
2. **Back up your save.** The mod uses your normal save. Copy this folder somewhere safe:
   - Windows: `%APPDATA%\ArmoredCore6`
   - Proton: `steamapps/compatdata/1888160/pfx/drive_c/users/steamuser/AppData/Roaming/ArmoredCore6` in your Steam library
3. Unzip the mod anywhere and keep its files together.
4. Launch the profile from that folder:

   ```bash
   me3 launch -p ac6-garageskips.me3
   ```

### Together with ac6-roguelike

Its testing keys help with the recordings, and it keeps its own save, so your normal one stays as it is.

1. Copy `ac6_garageskips.dll` and `ac6-garageskips.ini` into the folder of ac6-roguelike.
2. Add these lines to the end of `ac6-roguelike.me3`:

   ```toml
   [[natives]]
   path = 'ac6_garageskips.dll'
   ```

3. In `ac6-roguelike.ini`, set `keys = true` for the testing keys (F2 wins the current mission) and `lock_menus = false` to open mission
   replay and the shop.
4. Launch `ac6-roguelike.me3` as usual.

## Settings

They are in `ac6-garageskips.ini`, next to the DLL, and count from the next start of the game.

| Section | Setting | Default | Meaning |
|---|---|---|---|
| `[log]` | `write_log` | `true` | Writes `ac6-garageskips.log` next to the DLL. In version 0.1, `false` turns the whole mod off |

## The recordings

Version 0.1 writes these files next to the DLL. Those of the session before are kept with `previous` in their names.

| File | Holds |
|---|---|
| `ac6-garageskips.log` | The windows, popups and commands, with the time of each |
| `ac6-garageskips.code.txt` | Functions of the game that the settings may have to change |
| `ac6-garageskips.machines.txt` | The scripts that run the garage and the missions |
| `ac6-garageskips.objects.txt` | What the game keeps in memory for the popups and movies |

They contain parts of the game, so do not publish them.

## Building

On Linux, with Rust, the target `x86_64-pc-windows-gnu` and `x86_64-w64-mingw32-gcc`:

```bash
tools/package.sh
```

`cargo test` runs the tests that need neither Windows nor the game. `tools/smoke-test.sh` needs Wine and Xvfb, and loads the DLL into a
stand-in for the game.

| Folder | Holds |
|---|---|
| `crates/core` | What works without the game: settings, and reading its data |
| `crates/game` | Finding and replacing functions of the game |
| `crates/mod` | The DLL |
| `dist` | The `.ini` and the me3 profile |
| `docs` | [internals.md](docs/internals.md): what is known about the game, and how far each setting is |
| `tools` | Packaging, and the test under Wine |
