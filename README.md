# Leonida Fashion

![Leonida Fashion](docs/images/cover.jpg)

A wardrobe menu for GTA VI on PC by **morechaoskev**, called Wardrobe Fashion up to version 0.5.1. Press
**F3** to try on clothes, hair, tattoos, jewelry and hats, save whole outfits, change the shape of your body,
browse by brand, or turn into anyone in the game. It works with keyboard and controller and needs no other mod.

**[Download the latest version](https://github.com/morechaoskev/leonida-fashion/releases/latest)** ·
[Mod page](https://gta6-mods.fr/en/wardrobe-fashion/) · [Full guide](docs/GUIDE.md) ·
[What's new](CHANGELOG.md) · [Building from source](docs/BUILDING.md)

| | |
|---|---|
| ![90 brands](docs/images/2-brands.jpg) | ![Search](docs/images/3-cross-patch-jeans.jpg) |
| ![Tattoos of anyone](docs/images/4-tattoos.jpg) | ![Body shape](docs/images/5-body-shape.jpg) |
| ![Your look stays](docs/images/6-your-look-stays.jpg) | ![Layers](docs/images/7-caps-and-chains.jpg) |
| ![Anyone's look](docs/images/8-anyones-look.jpg) | ![Settings](docs/images/9-settings.jpg) |
| ![With a controller](docs/images/10-controller.jpg) | |

- **A menu made of glass.** Big icons, in color or clear, in three sizes and with sounds.
- **Keyboard and controller.** The menu shows the buttons of what you use.
- **Outfits.** Save all you have on and put it on again with one press.
- **Your look stays.** Clothes, hair, beards and chains come back after loading, rides, missions and cutscenes, and
  your clothes stay on when you take somebody's look.
- **90 brands.** Each has its own page, and the search knows the real brand players see in it, like Nike for Eris.
- **Anyone's look on Jason or Lucia.** Somebody else's face, body or whole look, while they stay themselves.
- **Turn into anyone.** 2,432 people and 261 animals, until you change back.
- **Body shape.** Sliders for weight, muscle and each part of the body.
- **Tattoos of anyone.** All of one character's tattoos, or only some.
- **Layers.** Several chains at once, or a T-shirt under a hoodie under a jacket.
- **Easy to find.** Sorted by type and color, with a search and a list of what you wore last.

## Install

1. Right-click the zip, choose **Extract All**, and open the new folder.
2. Start `Install.bat`. It finds your launcher, puts the mod into its `mods` folder and checks that it stays
   there. If Windows shows a blue window, click **More info**, then **Run anyway**.
3. Start the game while that window is open: it tells you when the mod runs. Then press **F3**.

It knows VODKA, LARP More Better and the other larps, Nerr, Tequila, darner, Clancy, jaxe, VIctory and more. If
it can't find yours, drag the launcher's folder onto `Install.bat`.

**By hand,** copy `LeonidaFashion.asi` into the folder your launcher loads mods from, straight in, not in a folder
of its own. That one file is all you need: it works without VISE and without VIper.

| Launcher | Folder |
|---|---|
| VODKA | `mods` beside `vodka.exe`, most often `%LOCALAPPDATA%\VODKA\mods` |
| LARP More Better | `mods` beside `larp-launcher.exe`, or `%LOCALAPPDATA%\larp\mods` |
| LARP, Nerr | `mods` in the launcher's main folder, or `%LOCALAPPDATA%\larp\mods` |
| Tequila, darner | `mods` beside `tequila.exe` or `darner.exe` |
| Clancy, jaxe | `mods` in the launcher's main folder |
| VIctory | `%LOCALAPPDATA%\victory\mods` |
| VISE | `plugins` beside `vise_core.dll` |
| VIper | `viper_wardrobe_fashion.dll` into `%LOCALAPPDATA%\VIper\mods` |

With VODKA, **Native mods** has to be on in the launcher's **Mods** tab. Game version 1.0.2.1 is the one
the mod knows; with another it does nothing and says so in its log.

**To update,** close the game and start `Update.bat`, or replace the file yourself. If you still have `WardrobeFashion.asi`, the mod under its
old name, delete that one: two copies never run at once, but the older file is of no use any more. Your saved
looks and settings come along by themselves at the first start.

**To use another key,** choose one from F1 to F12 under **Settings → Menu key**. You can also set it before the
first start: make a text file named `LeonidaFashion.toml` next to `LeonidaFashion.asi`, with these two lines, and
put your key in place of F3. A key chosen in the menu goes before the one in this file.

```toml
[keys]
menu = "F3"
```

F3 is also **Clean recording** in Kerosene (it hides what Kerosene draws), and VIper Multiplayer and
Kyoda's Better Bodyguard use it too. With one of them, both things happen at once: give one mod a different
key.

**With ViceHook or Kerosene and VISE together,** look at `xinput1_4.dll` beside `vodka.exe`. Each of them
starts through a file of that name, so the one you installed last takes the place of the other. If that is
ViceHook's, VISE doesn't start and nothing in `plugins` loads. This mod doesn't mind: put it into `mods` then.

**To remove the mod,** choose **Forget what is kept** in its settings, then delete the file and the folder
`%LOCALAPPDATA%\LeonidaFashion`.

## Controls

| | Keyboard | Controller |
|---|---|---|
| Open or close | F3 | Hold View + D-pad down |
| Move | Arrows | D-pad or left stick |
| Another tab | Ctrl+Left and Right | LB and RB |
| Another color | Shift+Left and Right | LT and RT |
| Put on, take off, open | Enter | A / Cross |
| Back | Backspace or Esc | B / Circle |
| Search | `/` or just type | Y / Triangle |

All controls are in the [guide](docs/GUIDE.md#the-menu).

## If it doesn't open

- Start `Check.bat`, then the game. It says what is wrong and writes `Leonida Fashion report.txt`. Post that file in
  the [issues](https://github.com/morechaoskev/leonida-fashion/issues).
- **LARP More Better:** take 0.9.0 or newer of this mod, and start with the normal Play button. A clean launch and
  safe mode, which can follow a crash, load no mods.
- If the file is gone from the `mods` folder, your virus scanner took it away: allow it there.

## Credits

What the mod knows about the game and how it works with it comes from these projects.

Under the GPL (3.0 or later):

- [KucaMeow's Appearance Menu](https://github.com/KucaMeow/viper-appearance-menu)
  ([store version](https://github.com/viper-mods/mod-appearance-menu)): reading the clothing list,
  loading NPC clothing sets, the steps for changing clothes and for becoming someone else, the names
  of the characters, the camera distances, and more controls for the shape of the body. That mod also has
  face sliders and presets.
- [Modmee's Character Editor](https://github.com/Modmee/modmee-character-editor): which clothes the game puts on somebody in bed, how to move
  the camera on every frame, that Jason and Lucia can wear the face of others, how to hide and hold a body, how
  the points of a face are kept and how much higher Jason's sits, and how to tell the graphics card of a change
  (`src/gpu.rs` is its `renderer_call.hpp` in Rust).
- [Save Garage](https://github.com/NotHGM/save-garage) by NotHGM: what of somebody's look is better left out
  when Jason or Lucia wear it.
- [Lucia Morph](https://github.com/ssyst3mfr/lucia-morph): that a main character stays who they are with other
  pieces on, and what the two are made of.
- [ShutterSix](https://github.com/t12lve/ShutterSix): that a clip of the face has to start again before it ends.
- VIper's Better Outfit Layers: that the game lets a character wear several pieces of one kind.
- [VIper](https://github.com/viper-community/viper): the framework the mod is written with and which is
  built into the file, how to find and hook the running game, the list of what NPCs wear, and how to build
  a screen for this game.

Under the MIT license, which is at the top of `src/designs.txt`:

- [Kerosene](https://github.com/ACDevkit/Kerosene) by ACDevkit and its contributors: the
  [catalog](https://kerosene.gg/research/peds/wardrobe-catalog/) with the names and colors of Jason's
  and Lucia's clothes, where the game keeps the list of all that somebody has on, who the characters are, and
  how the shape of a body is changed. Kerosene has the last one from Modmee's Character Editor, KLVS and
  Z-ROX.

From notes only, without any code of it:

- [ExtendedShops](https://github.com/iMex6K/ExtendedShops): that clothing sets must not be given back and
  asked for in one moment.

Names of the game's clips for the face come from
[OnlyMoisties' list](https://github.com/OnlyMoisties/gta6-native-db), and how long they are from the
[Florinida Research Library](https://github.com/ItsMK1/florinida-research-library).

Names of the game's files, which say what shape a piece has and whose body it is made for:

- [OpenVI-CE's strings database](https://github.com/OpenVI-CE-Team/GTA6-StringsDatabase), as collected by
  [Vice Viewer VI](https://github.com/rpfexplorer/ViceViewerVI). The mod has only hashes of them.

The menu's symbols are from [Phosphor Icons](https://github.com/phosphor-icons/core), those of the brands from
Microsoft's [Fluent Emoji](https://github.com/microsoft/fluentui-emoji) (both MIT), and a few are drawn here. Its
font is [Inter](https://github.com/rsms/inter). The brands are written in about 70 fonts from
[Google Fonts](https://github.com/google/fonts). All fonts are under the SIL Open Font License. The licenses
and the list of the fonts are in [`ui/licenses/`](ui/licenses/). The logo is made for this mod (`ui/make_glass.py`, from
[Nunito](https://github.com/googlefonts/nunito), SIL Open Font License). The sounds are cut (`ui/make_sounds.py`) from
recordings of real instruments by the
[University of Iowa Electronic Music Studios](https://theremin.music.uiowa.edu/MIS.html), which are free to use.

How the game keeps what a character owns was learned from
[Kerosene](https://github.com/ACDevkit/Kerosene) (MIT).

## License

GPL-3.0 or later. See [LICENSE](LICENSE). If you pass the mod on, pass this source on with it.
