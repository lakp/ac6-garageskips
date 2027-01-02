# ac6-garageskips

A mod for Armored Core VI: Fires of Rubicon that hides what interrupts you: garage dialogue, unlock messages,
tutorials, mission briefings that start by themselves, cutscenes, story movies, and popups for rewards and data logs.

**Version 0.5 is a test version.**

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
| `[garage]` | `disable_garage_dialogue` | `true` | Skips all voices in the garage, and the scenes that play there, such as the one on your first visit. Voices in missions, the arena and training always play |
| | `disable_garage_delays` | `true` | Skips the wait when you return to the garage, before its messages and menu appear |
| | `disable_unlock_messages` | `true` | Hides the popups in the garage that say what was unlocked. It is unlocked all the same |
| | `disable_tutorials` | `true` | Hides all tutorials, in menus, missions and training |
| | `disable_mission_briefings` | `true` | Skips the briefing that starts by itself when you pick a mission for the first time. You can still watch it from the sortie screen |
| | `disable_launch_scenes` | `true` | Skips your AC leaving the garage, and the scenes that open arena fights |
| | `disable_startup_scenes` | `true` | Skips your AC starting up at the beginning of missions, arena fights and training |
| | `disable_mission_scenes` | `true` | Skips the story scenes in missions, and the endings |
| | `disable_story_movies` | `true` | Skips the movies after some missions, the endings, and the credits |
| `[rewards]` | `disable_emblem_notifications` | `true` | Hides the large popups for emblems. You get them all the same |
| | `disable_blueprint_notifications` | `true` | The same for blueprints (AC data) |
| | `disable_ost_notifications` | `true` | The same for OST chips |
| | `disable_loghunt_notifications` | `true` | The same for new Loghunt ranks |
| | `disable_part_notifications` | `false` | The same for parts |
| | `disable_data_log_notifications` | `true` | Hides the popups for data logs that you find in missions |
| `[log]` | `write_log` | `true` | Writes `ac6-garageskips.log` and records the game, for further development |

The recordings are written next to the DLL. They contain parts of the game, so do not publish them.

## For developers

Building needs a stable Rust toolchain and mingw-w64 (`gcc-mingw-w64-x86-64` on Debian and Ubuntu).

```bash
rustup target add x86_64-pc-windows-gnu
```

| Command | Does |
|---|---|
| `cargo test` | Runs the tests that need neither Windows nor the game |
| `tools/smoke-test.sh` | Loads the DLL into a stand-in for the game. Needs Wine and Xvfb |
| `cargo run -p garageskips-core --example check-scripts -- <files>` | Checks what the mod would change in scripts of the game that it recorded, `ac6-garageskips.machines.txt` |
| `tools/package.sh` | Builds the DLL and zips it. With `--no-default-features`, `write_log` only writes the log and does not record the game |

[docs/findings.md](docs/findings.md) has what we know about the game, what we tried, and how each setting is to work.
