# Leonida Fashion

![Leonida Fashion](docs/images/cover.jpg)

A wardrobe menu for GTA VI on PC by **morechaoskev**, called Wardrobe Fashion up to version 0.5.1. Press
**F3** to try on clothes, hair, tattoos, jewelry and hats, save whole outfits, change the shape of your body,
browse by brand, or turn into anyone in the game. It is one file and needs no other mod.

**[Download the latest version](https://github.com/morechaoskev/leonida-fashion/releases/latest)** ·
[Test version 0.7.0](https://github.com/morechaoskev/leonida-fashion/releases/tag/v0.7.0) ·
[Mod page](https://gta6-mods.fr/en/wardrobe-fashion/) · [Full guide](docs/GUIDE.md) ·
[What's new](CHANGELOG.md) · [Building from source](docs/BUILDING.md)

| | |
|---|---|
| ![90 brands](docs/images/2-brands.jpg) | ![Search](docs/images/3-cross-patch-jeans.jpg) |
| ![Tattoos of anyone](docs/images/4-tattoos.jpg) | ![Body shape](docs/images/5-body-shape.jpg) |
| ![Your look stays](docs/images/6-your-look-stays.jpg) | ![Layers](docs/images/7-caps-and-chains.jpg) |

- **Outfits.** Save all you have on and put it on again with one press.
- **Your look stays.** Clothes, hair, beards and chains come back after loading, rides, missions and cutscenes.
- **90 brands.** Each has its own page, and the search knows the real brand players see in it, like Nike for Eris.
- **Anyone's look on Jason or Lucia.** Somebody else's face, body or whole look, while they stay themselves (in the 0.7.0 test version).
- **Turn into anyone.** 2,432 people and 261 animals, until you change back.
- **Body shape.** Sliders for weight, muscle and each part of the body.
- **Tattoos of anyone.** All of one character's tattoos, or only some.
- **Layers.** Several chains at once, or a T-shirt under a hoodie under a jacket.
- **Easy to find.** Sorted by type and color, with a search and a list of what you wore last.

## Install

1. Close the game and open the folder your mods load from:
   - **VODKA:** the `mods` folder beside `vodka.exe`. In VODKA's launcher, **Mods → Folders → Open folder**
     opens it; Americas Launcher keeps VODKA in `%LOCALAPPDATA%\vodka`.
   - **VISE:** the `plugins` folder beside the program that runs the game.
2. Put `LeonidaFashion.asi` into it, straight in, not in a folder of its own. One of the two folders is
   enough; if the file is in both, only one of them runs.
3. Start the game. A few seconds after you are in, a message says the wardrobe is ready. Press **F3**.

With VODKA, **Native mods** has to be on in the launcher's **Mods** tab. Game version 1.0.2.1 is the one
the mod knows; with another it does nothing and says so in its log.

**To update,** close the game and replace the file. If you still have `WardrobeFashion.asi`, the mod under its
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
| Move | Up and Down | D-pad or left stick |
| Another color, or a slider | Left and Right | D-pad left and right |
| Put on, take off, open | Enter | A / Cross |
| Back | Backspace or Esc | B / Circle |
| Search | Just type | |

All controls are in the [guide](docs/GUIDE.md#the-menu).

## If it doesn't open

- Check that `LeonidaFashion.asi` is straight in `vodka\mods` or VISE's `plugins` folder.
- Coming from 0.3.0 or older, delete `viper_wardrobe_fashion.dll` from `%LOCALAPPDATA%\VIper\mods`.
- Logs are in `%LOCALAPPDATA%\LeonidaFashion\mods`. If there are none, nothing loaded the file.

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

Names of the game's files, which say what shape a piece has and whose body it is made for:

- [OpenVI-CE's strings database](https://github.com/OpenVI-CE-Team/GTA6-StringsDatabase), as collected by
  [Vice Viewer VI](https://github.com/rpfexplorer/ViceViewerVI). The mod has only hashes of them.

The screen uses shapes from Microsoft's [Fluent Emoji](https://github.com/microsoft/fluentui-emoji) and
[Phosphor Icons](https://github.com/phosphor-icons/web) (both MIT), and the fonts
[Unbounded](https://github.com/googlefonts/unbounded), [Mr Dafoe](https://fonts.google.com/specimen/Mr+Dafoe)
and [Manrope](https://github.com/googlefonts/manrope). The brands are written in about 70 fonts from
[Google Fonts](https://github.com/google/fonts). All fonts are under the SIL Open Font License. The licenses
and the list of the fonts are in [`ui/licenses/`](ui/licenses/).

## License

GPL-3.0 or later. See [LICENSE](LICENSE). If you pass the mod on, pass this source on with it.
