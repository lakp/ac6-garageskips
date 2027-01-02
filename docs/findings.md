# What we know about the game

Learned while making 0.1 to 0.3, in January 2027, with App Ver. 90, Regulation Ver. 1.09.1. "Seen" means recorded in the running game,
"Read" means read in the game's code or scripts but not seen in action, and a "Guess" is not confirmed by anything.

Addresses such as +0xd61af0 are offsets from the start of the game's module, and change with game updates.

## State machines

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
| `1:63 [9001500x]` | Comes before a [scene in the garage](#scenes-in-the-garage), and the script then waits | Seen once |
| `1:117 [..., kind, seconds, 0 to 2]` | Lets time pass, with a [fade](#delays-in-the-garage). `f336() == 1` once that is done | Read in part |
| `1:248 [0 to 2]` | Opens the [credits](#real-time-scenes), a different movie for each value | Seen with 1 |
| `1:226 [row]` | Opens a tutorial or an unlock message, a row of `TutorialParam` | Seen |
| `1:228 []` | Runs just before the garage's menu opens | Seen |
| `1:245 [row, 1]` | Closes a tutorial | Seen |
| `1:250 [0 or 1, item, count]` | Gives a part. With 0 first, a large popup followed once. 1 may mean without a popup | Seen, the meaning of the first value is a guess |
| `6:group [values]` | Runs another group and waits for it. The values become its `MachineArg` | Read |

Dropping a command is safe only if nothing waits for what it does.

## Garage voices

All voices in the garage go through three groups of `t001000000`. Each is called with the line and the caller's name.

| Group | For |
|---|---|
| 0x7fffffde | Messages from people |
| 0x7fffffd1 | The computer's voice, such as "One new message." The same states as above |
| 0x7fffffda | Conversations that are overheard |

*The groups are read, and all three were seen at work.*

The first two do this:

| State | Does | Goes on |
|---|---|---|
| 0, 7 | Waits for another group | 1 |
| 1, 2 | `1:63`, the caller | 3, after 2 seconds |
| 3 | `1:1`, the line | 4, once it is over |
| 4, 6 | `1:255` | 5, after 2.3 seconds |
| 5 | `1:229 [7]` | 8, once that is done |
| 8 | Ends the group | |

State 3 waits for the voice, so dropping `1:1` alone could hang the garage. Instead, 0.2 has the condition of the first state lead
to the last. This is plain data, so it needs no hook. The mod checks every half second whether the script was loaded again, and
makes the change on the game's thread. *Seen in the game:* no voice line was played in the garage, and its messages, popups and
menu came as usual. The script was loaded twice in that session, and changed both times.

Up to 0.4.0 the change was made when a command or a window ran, whichever came first. Since 0.4.1 it is only made when a window runs, and the
hook for commands only serves to record. In four recordings, six windows such as `01_060_Caption` and `01_LetterBox` opened with
the title and never closed. *Seen.* So one most likely runs in every frame, during loading too. *Guess.* That the change still comes in time is to be tested in the game.

**0x7fffffda also fades the screen**, out and back in, and turns flag 3920 on in state 4. The group that calls it uses the flag to tell
whether the screen is back already: if the flag is off, it fades in by itself, as it does without a conversation, and if it is on, it
only turns it off again. So the flag has to **stay off** when the whole conversation is skipped, or the screen could stay black. *Read.*

### Scenes in the garage

Group 0x7ffffff8 decides what comes when the player enters the garage. Three of its states do nothing but `1:63` and wait for
`f320(7) == 1`, and each leads to a voice:

| State | Value | When | Then |
|---|---|---|---|
| 2 | 90015000 | The first visit, after Illegal Entry (2010) | 74, the voice 910001010 |
| 6 | 90015001 | The first visit of another playthrough | 75, the voice 910011010 |
| 48 | 90015002 | The same, if the flags 6000 and 6001 are on | 118, the voice 910020010 |

*The states are read, the first one was seen.* The key guide opened 5 seconds after it, and the script went on 0.3 seconds after
the key guide closed.

A player heard ALLMIND and Walter on the first visit with 0.2, although the script played no voice line. So their lines are most likely
part of this scene. *Guess, by elimination.*

0.3 has every condition that leads to one of these states lead to what comes after it. *The three places were found in the recorded
script, not seen in the game yet.*

### Delays in the garage

In 57 recorded returns the menu opened 3.1 seconds after the script had begun (`1:227`), or 2 seconds later if there was a message. The loading
screen closed after 1 second. *Seen.* The script waits three times. *Read:*

| Group | Waits for | Seconds |
|---|---|---|
| 0x3e8, state 7 | `1:117` with kind 3 and 1 second, then `f103() >= 1.5`, the age of the state | 1.5, of which about 0.5 are after the loading screen |
| 0x7ffffffe | `1:117` with kind 1 and 0.5 seconds, then `f336() == 1`. There is such a state for each of five chapters | 1.5 *(seen)* |
| 0x7ffffff0 | `f103() >= 2`, and nothing else. 42 states call it, each before a message | 2 |

What the kinds do is unknown. An overheard conversation goes 2, 3, 2, 3.

**The second wait cannot be left out.** Next to each state that fades is one for when flag 3920 is on, which a conversation turns on. It only
turns the flag off, and leads to the same state. 0.5.12 had whatever leads to the first lead to the second. The menu opened 2 seconds
sooner, but the garage stayed black. *Seen* in session 18. So this fade brings the picture back after loading, and the one of kind 3 before it
does not. Why the game can go without it after a conversation is unknown.

**The third can be left out**, but the mod no longer does. 0.5.12 and 0.5.13 changed the 2 in the condition to 0. The code of a condition has one
byte for a small number, 0x40 for 0, and no other condition shares this one. In session 18 the script went on at once. *Seen.* The player decided
to remove the setting for it, `disable_garage_delays`, so since 0.5.14 all three waits are as in the game.

The game ignores `1:117` while an earlier one still runs (*read*, at +0xb1be70), so with a shorter first wait it could ignore the fade that brings
the picture back.

## Tutorials and unlock messages

Both are windows of the class +0x39f4bc8: `02_Tutorial_Modal` has to be confirmed, `02_Tutorial_Toast` is a hint at the
side. What sets them apart is the row. **The step knows it:** its +0xa8 leads to an object that has the row at +0x08. *Seen in all that
were recorded, also for those without a command.*

| Rows | Kind |
|---|---|
| 21xxxxx | Unlock messages. The garage's script opens all of them |
| 20xxxxx | Tutorials of menus, such as 2001100, 2003100 and 2008100 |
| 14xxxxx, 15xxxxx, 16xxxxx | Tutorials that missions and training open |

"Prototype Issued: VE-60SNA" is row 2106000, and so an unlock message. The garage's script goes on by itself if no popup is
open. *Read.* The window opens 5 to 6 ms after the command. *Seen for 2100010, 2101030, 2101040,
2103000 and 2105000.* If there are several, each comes once the one before it is confirmed.

In training, a modal comes first and the hint about it after. *Seen: 1500000 then 1500001, and so on.*

**Most menus open their first-time tutorials without a command.** An exception is 2006000, by `1:226` in the garage.
*Seen* within 15 ms of the menu, for these:

- the mission list, mission replay and training: `02_Mission_Top`, `02_FreeMission_Top`, `02_TrainingMission_Top`
- `02_ColoringTop`, `02_610_DecalSetting_Top` and `02_EmblemEdit_EmblemSelect`
- `02_Archive` and `02_Tutorial_List`
- the arena and OS Tuning: `02_AcArena_Select` and `02_OsUpdate`

What remembers that a tutorial was shown is unknown. If it is the window, a menu asks again each time while they are hidden, and they
come back when the setting is turned off. *Guess.*

## Briefings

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

The parent is 0x10 into the window of the menu that opened it, so the mod can tell them apart without these addresses. *Seen.* 0.2 ends the
step of the first one with status 2, which is how it ended each time, also when the player skipped the movie. *Not seen in the game yet.*

## Reward popups

`02_GotReward`, of class +0x39bf4f0, is the large popup. ac6-roguelike opens the same one for its parts. There are five kinds, and
each has a function that makes its step:

| Kind | Function | Text | Shows | Called in the garage by | After a mission or arena fight by |
|---|---|---|---|---|---|
| 1 | +0x1014230 | 21000 | A part | +0xdbd470 | +0x10158d0 |
| 2 | +0x1013c40 | 21001 | A blueprint (AC data), by a pointer | +0xdbf360 | +0xdf5fb0 |
| 3 | +0x1014c10 | 21002 | An emblem, by its number | +0xdbf4c0 | +0xdf5fb0 |
| 4 | +0x1015190 | 21003 | OST chips, by two numbers: the amounts before and after | +0xdbeec0 | +0xdf5ea0 |
| 5 | +0x10153f0 | 21005 | Most likely a new Loghunt rank, as the rewards for one followed. From the object at +0x4e03a08, its +0x68 | +0xdbd650 | +0xdf6150, +0xe9a460 |

*All kinds are seen, the callers are read.* A player marked the popup of kind 4 as the one for OST chips in session 9.

**The step knows its kind.** Its +0xa8 leads to an object with the text's number at +0x44 and the kind at +0x48. *Seen in all
popups that were recorded.* So one place, the function that runs windows, can tell all kinds apart, and nothing about the
rewards themselves has to be touched.

Kind 3 is the emblem and kind 2 the blueprint. *Seen* in session 7: a player noted a blueprint and then two emblems, and the game opened
the kinds 2, 3 and 3.

*Seen:*

| When | Kinds, in order | Parent |
|---|---|---|
| After Illegal Entry, in the garage, after its messages and before its menu (twice) | 3 with the number 40, then 2 | +0x38e4920 |
| After an arena win, over `02_NpcArenaResult` | 4 from 0 to 2, then 2, then 3 with the number 1 | +0x397b560 |
| After another arena win | 1, then 2, then 3 with the number 46 | +0x397b560 |
| After that, in the garage before its menu | 3 with the number 36 | +0x38e4920 |
| After a training mission, 15 ms after the script's `1:250 [0, 10020100, 1]` | 1 | |
| A part from ac6-roguelike | 1 | +0x39ba438 |

Each popup opens about a second after the one before it, once that is confirmed.

Two more steps of the results screen, +0xe98450 and +0xe98490, lead to +0x10158d0. It makes one popup per part in a list, and none if the
list is empty. *Read.*

Results themselves are in `02_MissionResult`, of class +0x39c32b0, and those of the arena in `02_NpcArenaResult`, of class +0x397b490.

## Data logs

`02_ArchiveDialog`, of class +0x3978ed8, is the popup for a data log that was found in a mission. Its parent is +0x38e4920. *Seen* four times in
Illegal Entry, one of them marked by a player. It ended with status 2 each time. 0.3 ends its step that way before it opens.

Whether the log is added to the archive before the popup or by it is unknown. Hiding it may only be kept if the log is still
added.

## Scenes and movies of a mission

Fields of a row of `MissionParam`:

| Offset | Field |
|---|---|
| +0x20 | `sortieCutsceneIdx`, the launch |
| +0x21 | `returnCutsceneIdx`, the return |
| +0x22 | `cutsceneTalkOffsetId` |
| +0x28 | `briefingID` |
| +0x124 to +0x130 | The movies after the mission, from `ResultMovie0` on |

Movies between missions are in the window `01_Movie`, of the same class as briefings (+0x39c5dc0), with the parent +0x38e4920. They
come after the results and before the garage. The step is made by +0x1024110, which has the movie's number as its first value. *Seen:*

| Movie | After |
|---|---|
| 2000 | Illegal Entry |
| 2010 | Attack the Watchpoint (2050) |
| 2020 | Steal the Survey Data (3011) |

Its step ends with status 2 when the player skips it. *Seen.* No ending was seen in this window.
The mod hides each movie that follows a mission of the story, so since 0.5.11 the endings too, if they are in this window. The row of the
current mission is in the singleton `CSEventState`, at +0x24. *Read in ac6-roguelike, which uses it.* As the game may forget it before the
movie comes, the mod remembers that there was a mission until the garage or the title opens. Movies and scenes go by the same one since 0.4.1.

+0x4f2ecf8 leads to `CSMovie`, which plays movies. It has the main movie at +0xf0 while there is one, and those inside menus from +0x58
on. +0x16ee7d0 starts one by its number, or has it follow the one that is playing. +0x16ef2b0 stops one (0 is the main movie) and
forgets the one that was to follow. The skip key calls it. *Read.*

**The movie does not belong to its window.** The window only waits until `CSMovie` is done. *Read.* With only the window hidden, movie
2000 played in the garage, and a briefing played once its mission had started. *Seen* in session 9. So since 0.5 the mod also stops the main
movie once it has hidden such a window. It looks for it for up to 3 seconds and stops it until it is gone, unless a window for a movie that
may be seen opens first.

`01_CutsceneKeyGuide` shows the key for skipping. Its parent tells what it belongs to:

| Parent | Seen |
|---|---|
| +0x39c5e90, a part of the movie's window | During briefings and movie 2000 |
| +0x38e4920 | At the start of Illegal Entry, of an arena fight, and after the sortie from the garage. These are [real-time scenes](#real-time-scenes) |

On the first visit to the garage it opened with the parent of a movie too, but no window for a movie was recorded. That is a
[scene in the garage](#scenes-in-the-garage).

In Illegal Entry it opened with the parent +0x38e4920 twice: a second after the loading screen, and 66 seconds later, just before another
loading screen. The key guide over such scenes is made by +0xdc0da0.

Searching the code for functions that read these fields gave 69 for the scenes and 61 for the movies. Most only happen to use
the same offsets, so this does not tell which ones matter. The mod does not need them: it goes by the scene that is playing.

## Real-time scenes

Scenes that the game draws itself, unlike movies. They are the files `s*.cutscenebnd` in the game's `cutscene` folder, and a scene's number
is that of its file: `s10_00_0020` is 10000020.

`CSRemo` plays them. The pointer to it is at +0x4e17a80. The layout comes from public projects, and the recorded code agrees with it:
[momotori01/ARMORED-CORE-VI-VR-MOD](https://github.com/momotori01/ARMORED-CORE-VI-VR-MOD) (GPLv3, so nothing of its code is used here) and
[endynamoo/rubiconvr](https://github.com/endynamoo/rubiconvr), `docs/CUTSCENES.md`. Names of classes and tables are from
[vawser/Smithbox](https://github.com/vawser/Smithbox), those of files from [JKAnderson/BinderKeys](https://github.com/JKAnderson/BinderKeys).

| Where | What |
|---|---|
| `CSRemo` +0x08 | The manager |
| Manager +0xb0, +0xb8 | Linked list of the scenes that are playing, and how many. A node has its scene at +0x10 |
| Manager +0x150 | Flags: 1 a scene is active, 2 its camera is on the screen, 0x1000 it is to be skipped |
| Scene +0xb8 | Its number |
| Scene +0x130 | Not 0 if the player may not skip it. Set when the scene is made, from something that does not depend on the scene |
| Scene +0xb0 | Its data. Bit 2 at +0x30 is set if nobody may skip it. *Documented by momotori01* |

**Skipping:** the window with the key calls +0x11dd7b0 at +0xf544f7, which leads to +0x11f1610. That one takes the manager, a pointer to a
number (-1 for whichever is playing), and whether to force it. It asks +0x11ecc40 whether the player may skip the scene, and if so, or
if it is forced, sets the flag 0x1000. It only does so while the scene is on the screen. **Its result is always false**, so only the flag tells
whether it worked. *Read.*

There is a second way: if +0x1150810 or +0x1150660 says yes, the game leaves the flag alone and calls +0x11ede60 with the scene instead. *Read.*
What the two ask about is not known, and +0x11ede60 is not recorded. So a flag that is not set does not prove a refusal. Up to 0.5.16 the log called
it one: "the game does not let scene ... be skipped".

What follows is in the manager's work for each frame, +0x11f2e60. *Read:*

1. While a scene is not on the screen, it covers the screen with a color. That is the fade number 3 of the object at +0x4e1bda8.
2. While it is on the screen, it keeps that fade clear.
3. With the flag 0x1000, it fades to black over half a second instead. Once the fade is as dark as it can be, it ends the scene.

So if the flag is set while the scene still gets ready, the cover of 1 is taken for the black of 3, and the scene ends before anything of it
can be seen. Since 0.5.2 the mod sets the flag itself as soon as it sees a launch, an arrival or a shared scene, as the game's function only does
so once the scene is on the screen. Getting ready takes about a second, which stays.

For scenes of the story the mod waits until they are on the screen, because the game's function looks at the scene's data to tell
whether the player may skip it, and these may not be there earlier. It then sets the fade to black with +0x12d72c0, which works at once, and the
game ends the scene the next time it looks.

**Scripts can wait for a scene.** Question 321 (`f321()`) asks +0x11dd630 whether a scene is playing. *Read.* In Destroy the Special Forces Craft (3430,
`t010320000`) the group 7001, which comes before everything else, sets the flag 2000 and then waits until `f321() == 1`. With 0.5.2 the arrival was over
81 ms after it began, the script waited forever, and neither the voices nor the enemies started. *Seen* in session 11. In this mission the arrival
began 1.5 seconds after the loading screen opened, in others 2 to 5 seconds, so most likely the script was not running yet. In the other missions
the script ends this group first, and the arrival follows about 60 ms later.

Since 0.5.3 the mod changes this condition in all scripts of missions to `f321() <= 1`, which is always true. That is one byte, 0x95 to 0x91, in the formula
`82 41 01 00 00 84 a6 41 95 a1`. Of 34 recorded scripts of missions, 3430 and 3230 have it. In 3230 (`t010680000`) a group that runs beside the
others has it, and what follows is the same command that runs on the way without waiting. Scripts that no session recorded could wait in another way.

**Scenes show before the loading screen has closed.** The windows for loading only close once they have faded out. Scenes start about 1.2 seconds
before that, and a player saw them through the fade 0.1 seconds and more before the window was gone. *Seen* in session 10. So up to 0.5.1, which waited for the
window, a part of each scene could be seen. +0x126e930 decides when to show the world, which is the fade number 2. *Read:*

- While the fade 3 is black, it waits.
- If a scene is on the screen, it shows the world at once.
- If there is none, it fades in for half a second.

So a scene that ends before it appears leads to the last of these.

**The sound comes back with the world.** A player heard the first words of missions partly cut off once startup scenes were skipped. Voices then start
0.1 to 1.2 seconds after the scene began, and the loading screen closes after about 1.2 seconds. *Seen* in sessions 11 and 12. Two things in
`CSSound` (+0x4e29cc0) belong to that. *Read:*

- While +0x126e930 does not show the world yet, it sets the volume to 0 in every frame, with +0x163e2c0 (volume, seconds). Once it shows the
  world, it sets it to 1 in the same way, which fades it in. A scene on the screen makes that happen at once, so the fade is over long before
  such a scene ends. Nothing else that was saved calls this function.
- The byte +0x3fba tells that some sound is held back. +0x163eb40 lets go of it with +0x1641550 when the world or a scene is there, or once
  the seconds at +0x3fbc reach a limit while no scene plays. What is held back is unknown.

Since 0.5.8, when a startup scene ends before it appears, the mod turns the volume up with the game's next call, and leaves out the calls with 0
until the world appears, for 5 seconds at most. It also sets the seconds to their limit, so that the game lets go by itself. That this
is all that cuts off the words is a *guess*. The log has a line `SOUND` for it, which
tells whether the game held back any sound. 0.5.8 and 0.5.9 also logged how long the game would have taken.
In sessions 15 and 16 the game held sound back in five of nine starts: missions 2010, 4010 (twice) and 4020, and training 9100. It did not in mission 6020
and three arena fights, where another scene had come just before. But one had in 2010 too. *Seen.* So both parts are needed, as far as can be told.

**The scene that opens an arena fight starts its music.** With 0.5.13 and 0.5.14 the arena was silent, and had music with
`disable_launch_scenes = false`, as the player reported. So the music starts while the scene is on the screen, and never if it ends before it
appears, as it did since 0.5.2. 0.5.15 waited until it appeared and asked the game to skip it, and the music played. *Reported, session 20.*

The log of that session says three times that the game does not let the scene be skipped, but the player saw the scenes much shortened. So the
game most likely skipped them in its [second way](#real-time-scenes), which sets no flag, and the mod took that for a refusal. The scenes got
ready for 0.7 to 0.8 seconds, as they do if they are ended before they appear, and were over 0.53 to 0.57 seconds after the request. *Seen.* That
is about the same for 230000 and 240400, so it may be the time the skip takes, such as a fade (a guess). How long they are in full is not recorded.

Since 0.5.16 the mod ends these scenes by force once they are on the screen. *To be tested in the game:* whether the music starts in time. If not,
only 0.5.15's way is left, unless the music can be started otherwise.

**Scenes of a return:** `returnCutsceneIdx` names them, but none was ever seen. In sessions 8 to 12 there were 95 scenes that belong to no
mission in particular, and all of them were launches, arrivals or parts of arena fights. The player knows of none either. So no setting
speaks of them.

**Keeping a scene from starting** is something the game can do too: +0x11f1340 makes scenes, and leaves one out if the manager's flag
0x80000 is set and the scene's row in a table has a byte at +0x28. That is most likely `isRetryPlayCancel` in `CutsceneMapIdParam`, for a retry
from a checkpoint. *Guess.* The mod does not use it: whatever waits for the end of a scene may then wait forever, and only the
game's own list tells where that is fine.

| Numbers | What | The mod |
|---|---|---|
| 100000 | Leaving the garage. *Documented by momotori01* | Skips it |
| 200000 to 200012 | The AC starts up for a sortie. *Documented by momotori01*, also for an AC test. All 49 in sessions 8 to 12 came at the start: 200000 and 200011 in missions, 200010 in arena fights and some missions and trainings, 200012 in training and in missions 3030 and 3430 | Skips them, by a setting of their own since 0.5.4 |
| 210000 to 250020 | Shared by missions too. 230000, 240000, 240400 and 240500 start an arena fight, before 200010. 250020 came at the end of one, before the results. *Seen* | Skips them, those that start an arena fight only [once they appear](#real-time-scenes) |
| 500000, 500010 | `s00_50`. 500000 came in the middle of mission 4030. *Seen* | Skips them like those of the story |
| From 3200010 | Scenes of the story: 10000020 opens Illegal Entry and 10000010 is in the middle of it. In mission 4030 these are 41100030, and 41100000 and 41100010. *Seen* | Skips them in missions of the story and until the garage opens after one, with all other numbers from 260000 on |
| 30000000 | Opens Shut Down the Closure Satellites (6000). *Seen* | The same |
| 30000020, 30000040, 30000030 | Coral Release (6020): at the start, 2 seconds after the arrival, and when it is won, before the results. *Seen* | The same |

200010 (in the first arena fight) and 200012 (in training) did not let the player skip them for 5 seconds, which is all they last. *Seen.*
The game's answer stayed the same in all of 100 tries. In sessions 11 and 12 it agreed at the first try for all 16 scenes of the story. So since 0.5.6 the
mod acts once on each scene.
Whether a scene can be skipped does not go by its number: 200010 could be skipped in the three arena fights after that. The game asks a flag of the scene, +0x130, which it sets when it
makes the scene, and bit 2 of the scene's data at +0x30. *Read.* That it has to be watched once is a *guess*.
The mod forces the skip for all but scenes of the story. For those the game may have a reason. So at the start of a mission there can be two: one of the
story, which the player may skip, like 10100010 in 2120, and then the arrival.

For a moment the number of a new scene is 0. *Seen.*

**Endings come before the results.** Bring Down the Xylem (6010) was won in the story in session 17. *Seen*, in this order: scene 20200030,
`1:248 [1]`, the window `05_StaffRoll` with the credits, scene 20200070, the results, the garage. No `01_Movie` came. The game agreed to skip all of
these scenes, and the player skipped the credits by hand. In mission replay, 6020 has no credits. *Seen.*

**The credits** are a window like any other. Its constructor, +0xfbba70, starts one of the movies 7010, 7020 and 7030 and the music, and its
destructor stops both. So without the window there should be neither. *Read.* The script then waits for `f102() == 1`, as it does after other
menus. *Read.* The scripts of 6010, `t010750000` and `t010780000` have `1:248`.

Since 0.5.12 the mod ends the step of the credits before they open. In missions 6000 to 6999 it also ends scenes without asking the game,
which may refuse. Forcing one that the game refused has worked before, in training. In other missions it still asks. Missions 6000 and 6010 were won
in the story this way in session 19: in both, the last scenes ended, the credits did not open, and the results and the garage followed. The game did
not refuse a scene. *Seen.* In 6000 the order is scene 30000010, `1:248 [0]`, scene 30000050, the results.

The log has each scene with its number, the mission and what the mod takes it for, as `SCENE`, when it was on the screen, when it was skipped and when it was over.

## Windows and steps

- While a window is open, +0xd61af0 runs its step once per frame and opens the window in the first one. The step has the
  parent at +0x50, the name of the window at +0x60 and the window at +0x130.
- A step ended with status 2 when the player confirmed or it was over, and 3 when the player went back. *Seen.*
- If a step has no window after the first frame, it ends with status 3, as if it had been closed. *Read.* ac6-roguelike ends steps this
  way before they open a window.
- +0xd428b0 makes steps.
- A parent is another kind of object than a window. Using a window as one crashes the game.

## Setup

- Code can only be changed with `disable_arxan = true` in the `.me3` file, or the copy protection undoes it.
- me3 is offline by default, so `start_online = false` is not needed.

## Finding these after an update

Each pattern is next to the code that uses the place, in `crates/game/src`: +0xd61af0 in `windows.rs`, the scenes in `scenes.rs`, the movies in `movies.rs`, and, only for the
recorder, +0xaf40d0 (gives fixed parts) in `commands.rs` and +0xd428b0 in `menu.rs`. Each gave exactly one match. The places for scenes and
movies have one match each in the recorded code. The handler for commands is the function in a class's table that calls +0xaf40d0.

## Working next to ac6-roguelike

Both mods replace the function that runs windows, and while this one records, also the entry for commands. The order matters:

- ac6-roguelike finds the entry by the address in it. If this mod is first, it does not find it.
- So this mod looks up everything as soon as the game's window is there, waits until the start of +0xd61af0 has changed, and
  puts its hooks on top 3 seconds later.
- ac6-roguelike makes its changes again when the game undoes them, but leaves alone what holds anything but the original. So the
  hooks on top stay.

**Before 0.5.9, the recorder took the commands away from ac6-roguelike.** It replaced the entry on top of the filter of ac6-roguelike, but handed
each command on to the game's own function, which it had looked up before, instead of to what the entry held. So nothing got to that
filter, which blocks free parts and notices lost missions. This needed a build that records, with `write_log` on. *Shown by a test. The session
that works on ac6-roguelike reported it, after a player had got the MELANDER C3 parts from mission 4010.* *Seen in
session 16, with 0.5.10:* ac6-roguelike blocked all four parts after mission 4010, and began the story again in the same moment that mission 4020 was lost. Since 0.5.10, whatever replaces an entry is given what the entry held, so it cannot
hand on to anything else.
Neither log had an error, so "no error" says little about whether the other mod still works.

*Seen in the game with ac6-roguelike 1.3.0:* all hooks went in and neither log has an error, from a new game through a mission, the garage
and an arena fight. Both builds of 0.17.0 were tested in the stand-in for the game.

## What we tried

| Approach | Result |
|---|---|
| Replace the entry for commands in the table of their class | Works, and changes no code |
| Hook +0xd61af0 and +0xd428b0, 5 seconds after the game has a window | Works if this mod is alone. With ac6-roguelike, the order of the hooks matters, see above |
| Look everything up at once, and put the hooks on top of those of ac6-roguelike (0.1.1) | Works |
| End the step of a window before it opens (0.2) | Works for tutorials and unlock messages. The next one follows within 20 ms |
| Have the first state of a group lead to its last (0.2) | Works |
| Lead around the scenes of the garage (0.3) | Works. All 6 places in the script were changed each time |
| Ask the game to skip a scene, with the function that its key uses (0.4) | Works for some scenes, a second after they appear. The mod took the result of the function for an answer, which it is not |
| Force the skip, and make the screen black at once (0.5) | Works. Scenes are over within 50 ms, but the mod waited for the loading screen to close, and until then they could be seen |
| Set the flag for skipping before the scene appears (0.5.2) | Works. Launch and arrival scenes are over without having been on the screen. But mission 3430 never started, as its script waits for a scene |
| Turn the sound on before the world appears (0.5.8) | Works in the game, as the player reported. Both of its parts had something to do in session 15 |
| Ask again every 50 ms, up to 100 times, if the game refuses to skip a scene (0.5) | Never helped. Removed in 0.5.6 |
| Have scripts of missions not wait for a scene (0.5.3) | Works. Mission 3430 starts, and 3230 still does |
| Have the garage's script go around its fade (0.5.12) | The garage stayed black. Undone in 0.5.13 |
| Set the pause before messages to 0 seconds (0.5.12) | The script went on at once. Removed in 0.5.14, as the player decided |
| Hide the window of a movie (0.2 for briefings, 0.3 for others) | The movie plays later, without its window |
| Stop the movie as well (0.5) | Works |
| Search the code for functions that read the scenes and movies of a mission | Too many matches, 69 and 61. It does not tell which ones matter. Removed in 0.4.1 |

## How each setting is to work

| Setting | How | State |
|---|---|---|
| `disable_garage_dialogue` | The [voice groups](#garage-voices) of the garage's script end right away, and its [scenes](#scenes-in-the-garage) are left out | Works in the game |
| `disable_unlock_messages` | The step of a [tutorial window](#tutorials-and-unlock-messages) with a row 21xxxxx ends before the window opens | Works in the game |
| `disable_tutorials` | The same, with any other row | Works in the game, in a mission and in menus. Training is to be tested |
| `disable_mission_briefings` | The step of a [briefing](#briefings) ends before its window opens, if its parent is a mission list, and its movie is stopped | Works in the game |
| `disable_launch_scenes` | The game ends the [scene](#real-time-scenes) before it appears, also if the player may not skip it. This is for 100000 and 210000 to 250020. It ends 230000 to 249999 only once they are on the screen. Called `disable_launch_and_return_scenes` until 0.5.4 | Works in the game. The arena's music is to be tested |
| `disable_startup_scenes` | The same for 200000 to 200012. Part of the setting above until 0.5.3, and called `disable_arrival_scenes` in 0.5.4 | Works in the game, also in mission 3430 since 0.5.3. The sound is on early since 0.5.8, which the player reported to work |
| `disable_mission_scenes` | The game skips scenes of the story as soon as they are on the screen, but only if the player may skip them. In missions with an ending they end in any case | Works in the game, also for endings |
| `disable_story_movies` | The step of [`01_Movie`](#scenes-and-movies-of-a-mission) ends before its window opens, and its movie is stopped. So does that of the credits, `05_StaffRoll` | Works in the game, also for the credits |
| `disable_emblem_notifications` | The step of `02_GotReward` with the [kind](#reward-popups) 3 | Works in the game |
| `disable_blueprint_notifications` | The same with the kind 2 | Works in the game |
| `disable_ost_notifications` | The same with the kind 4 | Works in the game |
| `disable_loghunt_notifications` | The same with the kind 5 | Works in the game. That the kind is a Loghunt rank is a guess |
| `disable_part_notifications` | The same with the kind 1. The part has to be added all the same | Hides them in the game |
| `disable_data_log_notifications` | The step of [`02_ArchiveDialog`](#data-logs) ends before its window opens | Hides them in the game |

If something is not found with certainty when the game starts, its setting stays off and the log says so.

Limits that the settings keep to:

- Voices in missions, arena fights and training are never touched.
- Briefings can still be watched from the sortie screen.
- Endings and the credits are skipped too. The player decided that before 1.0. Until 0.5.10 they always played.
- Voices that belong to a scene of the story end with it.
- Each setting hides only its own kind. A message about an unlock can come with both a voice and a popup, and these belong
  to two settings.

## Recordings

| Session | With | Shows |
|---|---|---|
| 1 to 4 | ac6-roguelike 0.16.1, testing build | The garage's script and voices, an overheard conversation, unlock messages, both kinds of briefing, story movies, popups of parts, results |
| 5 | This mod, 0.1.0, by itself | Both kinds of briefing, tutorials in menus and training, a part after training |
| 6 | This mod, 0.1.1, and ac6-roguelike 1.3.0 | A new game, the movie after Illegal Entry, unlock messages, an arena win, four kinds of reward popup |
| 7 | The same | The same again, an arena win with a part, a tutorial by command in the garage |
| 8 | This mod, 0.2.0, and ac6-roguelike 1.3.0 | The settings for voices, unlock messages and tutorials at work, through all of Illegal Entry and the menus. Data logs |
| 9 | This mod, 0.4.1, and ac6-roguelike 1.3.0 | Illegal Entry, arena fights, mission 4030 and training with every setting on. Numbers of scenes, movies that play without their window, all kinds of reward popup |
| 10 | This mod, 0.5.1, and ac6-roguelike 1.3.0 | Scenes of Illegal Entry, missions 2050, 3230, 4000, 2120, 6000 and 6020, arena fights and training. Movies and briefings that stay away |
| 11 | This mod, 0.5.2, and ac6-roguelike 1.3.0 | Scenes that end before they appear, in 16 missions and trainings, and in arena fights. Mission 3430 does not start |
| 12 | This mod, 0.5.4, and ac6-roguelike 1.3.0 | Missions 3430, 3230, 3500, 4000 and 4010 without their scenes. Mission 3430 works again |
| 13 | This mod, 0.5.7, and ac6-roguelike 1.3.0 | The player saw no issues. The log is of a later start that only got to the title. The scripts are of the session before it: those of the garage and mission 3430 were changed. They also have another mission, `t010620000`, which needs no change |
| 14 | This mod, 0.5.9 | The player reported that all works. There are no logs of it |
| 15 | This mod, 0.5.10, and ac6-roguelike 1.3.1 | Missions 2010, and 6020 and 4010 in replay, all won with a testing key, training and three arena fights. No errors, and no hook was undone. Mission 4010 gave no fixed part by command, and no mission was lost, so nothing tells yet whether ac6-roguelike gets the commands |
| 16 | The same | Mission 4010 won in the story, with the commands for its four parts, which ac6-roguelike blocked. Mission 4020 lost, which it noticed. Sound was held back at both starts. No errors |
| 17 | This mod, 0.5.11, and ac6-roguelike 1.3.1 | The first ending: missions 5050, 5030 and 6010 won in the story, with the credits. ac6-roguelike began another playthrough. The player reported that the game goes on normally. No errors |
| 18 | This mod, 0.5.12, and ac6-roguelike | One entry to the garage, which stayed black without its fade. The menu opened all the same |
| 19 | This mod, 0.5.13, and ac6-roguelike 1.3.1 | Two endings, missions 6000 and 6010, without their credits. Missions 5050 and 5030, AC tests, and two arena fights, in which the player heard no music. The garage's picture was back. No errors |
| 20 | This mod, 0.5.15, and ac6-roguelike | Three arena fights with music. Their openings were much shortened, as the player reported, though the log calls them refused. No errors |

Not recorded yet:

- [ ] The scripts of the other missions
- [ ] Whether a hidden data log is in the archive
- [ ] The ending of Coral Release in the story
- [ ] An arena fight with 0.5.16, and whether it has music

## Finding out more

- With `write_log = true`, the mod writes these files next to the DLL. Each session overwrites those of the
  one before, but a file with scripts stays until a session finds scripts, which is after the title, so the files can be of different sessions. They contain parts of the game, so they are never committed or published, only what they show is written down here.

  | File | Holds |
  |---|---|
  | `ac6-garageskips.log` | What was hidden (`HIDDEN`), and the windows, popups and commands, with the time of each |
  | `ac6-garageskips.code.txt` | Functions of the game that the settings may have to change |
  | `ac6-garageskips.machines.txt` | The scripts that run the garage and the missions |
  | `ac6-garageskips.objects.txt` | What the game keeps in memory for the popups and movies |

- ac6-roguelike makes recording quicker, and keeps its own save. In `ac6-roguelike.ini`, `keys = true` turns on its testing keys, of which F2
  wins the mission, and `lock_menus = false` opens mission replay and the shop. A failed mission or a lost arena fight starts its
  story over.
- `cargo run -p garageskips-core --example check-scripts -- <files>` takes the `ac6-garageskips.machines.txt` of any sessions, makes the
  mod's changes in those scripts, and fails if one cannot be made. Run it after changing what the mod does to scripts: it has found a mistake
  that made-up data did not show. A script that was recorded after the mod had changed it has nothing left to change.
- `tools/smoke-test.sh` loads the DLL into a stand-in for the game in Wine. With `ROGUELIKE_DLL` set to a build of ac6-roguelike, it
  loads both. It cannot show what the real game does.
