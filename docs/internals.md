# Internals

What is known about the game, and how each setting is to use it.

- [Status](#status) of each setting, and what is still missing
- [What is known about the game](#what-is-known-about-the-game)
- [Working next to ac6-roguelike](#working-next-to-ac6-roguelike)
- [Recordings](#recordings) this is based on

Everything here is for App Ver. 90, Regulation Ver. 1.09.1. Addresses such as +0xd61af0 are offsets from the start of the
game's module, and change with game updates.

How sure something is:

| Word | Meaning |
|---|---|
| **Seen** | Recorded in the running game |
| **Read** | Read from the game's code or scripts, not seen in action |
| **Guess** | Fits what is known, but nothing confirms it |

Keep this up to date: when a recording or a test settles something, change its entry here in the same commit.

## Status

Nothing is hidden yet. Version 0.1 only records.

| Setting | Where to stop it | Still missing |
|---|---|---|
| `disable_garage_dialogue` | The [voice groups](#garage-voices) of the garage's script | A test in the game |
| `disable_unlock_messages` | Command 1:226 with a row 21xxxxx | A test in the game |
| `disable_tutorials` | Command 1:226 covers those in missions. Those of [menus](#tutorials-and-unlock-messages) come without a command | The place where menus ask for them |
| `disable_mission_briefings` | The step that the [mission list](#briefings) makes | How to get on to the sortie screen without the movie |
| `disable_launch_and_return_scenes` | `sortieCutsceneIdx` and `returnCutsceneIdx` of the mission | Who reads them, a recording, and whether skipping is safe |
| `disable_story_movies` | The step that [+0x1024110](#scenes-and-movies-of-a-mission) makes, which knows the movie's number | Which numbers are endings, and a test in the game |
| `disable_emblem_notifications` | One of the [reward steps](#reward-popups) | A recording that tells which |
| `disable_blueprint_notifications` | One of the reward steps | The same |
| `disable_part_notifications` | `02_GotReward` with a part in it | How to end the step without the window. The part has to be added all the same |

If something is not found with certainty when the game starts, its setting stays off and the log says so.

Limits that the settings keep to:

- Voices in missions, arena fights and training are never touched.
- Briefings can still be watched from the sortie screen.
- Endings always play.
- Each setting hides only its own kind. A message about an unlock can come with both a voice and a popup, and these belong
  to two settings.

## What is known about the game

### State machines

State machines ("ESD") run the garage and the missions. They are in the singleton `EsdRepository`, by name. The garage is
`t001000000`, and missions have one each, such as `t010770000` for a training mission. A machine has groups, a group has
states, and a state has commands and conditions that lead to other states.

Commands are written `bank:number [values]`. Those of bank 1 go to one function, +0x179f7d0, which the machines reach
through its class's table, at +0x3b84110. **Replacing that entry changes no code**, so the copy protection does not mind.
*Seen: ac6-roguelike blocks commands this way, and the recorder follows them.*

| Command | Does | |
|---|---|---|
| `1:1 [line, -1, -1, 0]` | Plays a voice line, a row of `TalkParam`. The last value is 0 in the garage's script, 1 in missions | Seen |
| `1:11 [flag, 0 or 1]` | Turns an event flag off or on | Seen |
| `1:63 [title]` | Comes just before `1:1`, with the row of the caller's name | Seen |
| `1:117 [...]` | Fades the screen | Guess, from where it stands |
| `1:226 [row]` | Opens a tutorial or an unlock message, a row of `TutorialParam` | Seen |
| `1:228 []` | Runs just before the garage's menu opens | Seen |
| `1:245 [row, 1]` | Closes a tutorial | Seen |
| `1:250 [0 or 1, item, count]` | Gives a part. With 0 first, a large popup followed once. 1 may mean without a popup | Seen, the meaning of the first value is a guess |
| `6:group [values]` | Runs another group and waits for it. The values become its `MachineArg` | Read |

Dropping a command is safe only if nothing waits for what it does.

### Garage voices

All voices in the garage go through three groups of `t001000000`. Each is called with the line and the caller's name.

| Group | For |
|---|---|
| 0x7fffffde | Messages from people |
| 0x7fffffd1 | The computer's voice, such as "One new message." The same states as above |
| 0x7fffffda | Conversations that are overheard |

*The groups are read, and all three were seen at work. Leading around them was not tried in the game yet.*

The first two do this:

| State | Does | Goes on |
|---|---|---|
| 0, 7 | Waits for another group | 1 |
| 1, 2 | `1:63`, the caller | 3, after 2 seconds |
| 3 | `1:1`, the line | 4, once it is over |
| 4, 6 | `1:255` | 5, after 2.3 seconds |
| 5 | `1:229 [7]` | 8, once that is done |
| 8 | Ends the group | |

State 3 waits for the voice, so dropping `1:1` alone could hang the garage. Instead, the condition of state 0 should lead to
state 8. They are plain data, so this needs no hook, but the game may load the machine again on a later visit.

**0x7fffffda is different.** Around the talk it fades the screen, and it turns flag 3920 on in state 4. Other groups check
that flag, so it has to come on even if the conversation is skipped. *Seen:* it came on right after the talk, and the garage
turned it off again 6.5 seconds later.

### Tutorials and unlock messages

Both are windows of the class +0x39f4bc8: `02_Tutorial_Modal` has to be confirmed, `02_Tutorial_Toast` is a hint at the
side. What sets them apart is the row:

| Rows | Kind |
|---|---|
| 21xxxxx | Unlock messages. The garage's script opens all of them |
| 15xxxxx, 16xxxxx | Tutorials that missions and training open |

"Prototype Issued: VE-60SNA" is row 2106000, and so an unlock message. The garage's script goes on by itself if no popup is
open, so dropping `1:226` should be enough there. *Read.* The window opens 5 ms after the command. *Seen for 2101030, 2100010 and
2101040.*

In training, a modal comes first and the hint about it after. *Seen: 1500000 then 1500001, and so on.*

**Menus open their first-time tutorials without a command.** *Seen* within 15 ms of the menu, for these:

- the mission list, mission replay and training: `02_Mission_Top`, `02_FreeMission_Top`, `02_TrainingMission_Top`
- `02_ColoringTop`, `02_610_DecalSetting_Top` and `02_EmblemEdit_EmblemSelect`
- `02_Archive` and `02_Tutorial_List`

+0x13dbcf0 and +0x13dc9b0 use the window's name. The first calls the second, and may be what decides whether a tutorial
opens. *Guess.*

### Briefings

The movie is the window `01_MovieForBriefing`, of class +0x39c5dc0, both times. Its parent tells who opened it:

| | Opened by | Parent |
|---|---|---|
| By itself, for a mission picked for the first time | The mission list, before the sortie screen | +0x39c4e38 |
| By the player | The sortie screen, `02_Mission_Preparing` | +0x39c2528 |

*Seen, five times by itself and three times by the player.* When the first one ends, the sortie screen opens about 20 ms later.

Picking a mission makes a step with +0x102a5e0 each time. That step was of another class (+0x390cf78) the one time that the
briefing came, and of +0x3871858 the other times. +0x1027170, which it calls, leads to where this is decided. The movie's
step is made in +0x101f760, which calls +0xcce520 with the movie's number. If that number is -1, it makes no movie.
*The classes are seen, the rest is read.*

So the best place is where +0x101f760 looks at the number, or the choice before it. *Guess.*

### Reward popups

`02_GotReward`, of class +0x39bf4f0, is the large popup. ac6-roguelike opens the same one for its parts.

Three steps of the game lead to it, each with a list of its own:

| Code | Takes its list from | For |
|---|---|---|
| +0xe98450, +0xe9a220 | The results screen | Loghunt and arena rewards |
| +0xe98490, +0xe9a3c0 | The object at +0x4e03a08, its +0x40 | Unknown. Emblems and blueprints are a guess |
| +0xe9a460 | The same object, its +0x68 | Unknown |

The first two make one popup per entry with +0x10158d0. If a list is empty, they make none. *Read.* Emptying a list before it
gets there would hide the popups, but it must be certain that the list does nothing else.

*Seen:* after a training mission, the garage's script gave a part with `1:250 [0, 10020100, 1]`, and the popup opened 15 ms later,
before the garage's menu.

Results themselves are in `02_MissionResult`, of class +0x39c32b0.

### Scenes and movies of a mission

Fields of a row of `MissionParam`:

| Offset | Field |
|---|---|
| +0x20 | `sortieCutsceneIdx`, the launch |
| +0x21 | `returnCutsceneIdx`, the return |
| +0x22 | `cutsceneTalkOffsetId` |
| +0x28 | `briefingID` |
| +0x124 to +0x130 | The movies after the mission, from `ResultMovie0` on |

Movies between missions are in the window `01_Movie`, of the same class as briefings (+0x39c5dc0), with the parent +0x38e4920. They
come after the results and before the garage. The step is made by +0x1024110, which has the movie's number as its first value. *Seen
twice:* movie 2010 after Attack the Watchpoint (2050), and 2020 after Steal the Survey Data (3011).

Searching the code for functions that read these fields gave 69 for the scenes and 61 for the movies. Most only happen to use
the same offsets, so this does not tell which ones matter. Recording a mission with such scenes has to.

### Windows and steps

- While a window is open, +0xd61af0 runs its step once per frame and opens the window in the first one. The step has the
  parent at +0x50, the name of the window at +0x60 and the window at +0x130.
- A step ended with status 2 when the player confirmed or it was over, and 3 when the player went back. *Seen.*
- If a step has no window after the first frame, it ends with status 3, as if it had been closed.
- +0xd428b0 makes steps.
- A parent is another kind of object than a window. Using a window as one crashes the game.

### Finding these after an update

The patterns for +0xaf40d0 (gives fixed parts), +0xd428b0 and +0xd61af0 are in `crates/game/src/locate.rs`. Each gave exactly one
match. The handler for commands is the function in a class's table that calls +0xaf40d0.

### Setup

- Code can only be changed with `disable_arxan = true` in the `.me3` file, or the copy protection undoes it.
- me3 is offline by default, so `start_online = false` is not needed.

## Working next to ac6-roguelike

Both mods replace the entry for commands and the function that runs windows, and the order matters:

- ac6-roguelike finds the entry by the address in it. If this mod is first, it does not find it.
- So this mod looks up everything as soon as the game's window is there, waits until the start of +0xd61af0 has changed, and
  puts its hooks on top 3 seconds later.
- ac6-roguelike makes its changes again when the game undoes them, but leaves alone what holds anything but the original. So the
  hooks on top stay.

*Tested with the public and the developer build of 0.17.0 in the stand-in for the game, not in the game yet.*

Its testing keys and open menus help with recordings, see the [README](../README.md#together-with-ac6-roguelike). A failed mission or a
lost arena fight starts its story over.

## Recordings

| Session | With | Shows |
|---|---|---|
| 1 to 4 | ac6-roguelike 0.16.1, testing build | The garage's script and voices, an overheard conversation, unlock messages, both kinds of briefing, story movies, popups of parts, results |
| 5 | This mod, 0.1.0, by itself | Both kinds of briefing, tutorials in menus and training, a part after training |

Not recorded yet:

- [ ] A new emblem, and a new blueprint
- [ ] The launch and return scenes
- [ ] A session next to ac6-roguelike

Recordings contain parts of the game. They are never committed or published, only what they show is written down here.
