# ac6-garageskips

A mod for Armored Core VI: Fires of Rubicon that is to hide what interrupts you between missions: garage dialogue, unlock messages,
tutorials, mission briefings that start by themselves, and the large popups for emblems and blueprints.

**Version 0.1 is a test version. It only records what the game does, and hides nothing yet.**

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

To use it with other mods, such as ac6-roguelike, copy `ac6_garageskips.dll` and `ac6-garageskips.ini` next to their profile, and add the DLL
to it:

```toml
[[natives]]
path = 'ac6_garageskips.dll'
```

## Settings

They are in `ac6-garageskips.ini`, next to the DLL, and count from the next start of the game.

| Section | Setting | Default | Meaning |
|---|---|---|---|
| `[log]` | `write_log` | `true` | Writes `ac6-garageskips.log` next to the DLL. In version 0.1, `false` turns the whole mod off |

Version 0.1 also writes its recordings next to the DLL. They contain parts of the game, so do not publish them.

## For developers

Building needs a stable Rust toolchain and mingw-w64 (`gcc-mingw-w64-x86-64` on Debian and Ubuntu).

```bash
rustup target add x86_64-pc-windows-gnu
```

| Command | Does |
|---|---|
| `cargo test` | Runs the tests that need neither Windows nor the game |
| `tools/smoke-test.sh` | Loads the DLL into a stand-in for the game. Needs Wine and Xvfb |
| `tools/package.sh` | Builds the DLL and zips it |

[docs/findings.md](docs/findings.md) has what we know about the game, what we tried, and how each setting is to work.
