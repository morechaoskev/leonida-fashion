# Wardrobe Fashion

![Wardrobe Fashion](docs/images/cover.jpg)

A wardrobe menu for GTA VI on PC by **morechaoskev**. Press **F3** to try on clothes, hair, tattoos,
jewelry and hats, browse by brand, or turn into anyone in the game. It is one file and needs no other mod.

**[Download the latest version](https://github.com/morechaoskev/wardrobe-fashion/releases/latest)** ·
[Mod page](https://gta6-mods.fr/en/wardrobe-fashion/) · [Full guide](docs/GUIDE.md) ·
[What's new](CHANGELOG.md) · [Building from source](docs/BUILDING.md)

![The menu](docs/images/menu.jpg)

Jason and Lucia always keep underwear on, so taking clothes off or changing into a dress never leaves them
bare. Underwear or swimwear you pick takes the place of the default.

## Install

1. Close the game and open the folder your mods load from:
   - **VODKA:** the `mods` folder beside `vodka.exe`. In VODKA's launcher, **Mods → Folders → Open folder**
     opens it; Americas Launcher keeps VODKA in `%LOCALAPPDATA%\vodka`.
   - **VISE:** the `plugins` folder beside the program that runs the game.
2. Put `WardrobeFashion.asi` into it, straight in, not in a folder of its own. One of the two folders is
   enough; if the file is in both, only one of them runs.
3. Start the game. A few seconds after you are in, a message says the wardrobe is ready. Press **F3**.

With VODKA, **Native mods** has to be on in the launcher's **Mods** tab. Game version 1.0.2.1 is the one
the mod knows; with another it does nothing and says so in its log.

**To update,** close the game and replace the file.

**To use another key,** make a text file named `WardrobeFashion.toml` next to `WardrobeFashion.asi`, with
these two lines, and put your key in place of F3:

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
`%LOCALAPPDATA%\WardrobeFashion`.

## Controls

| | Keyboard | Controller |
|---|---|---|
| Open or close | F3 | Hold View + D-pad down |
| Move | Up and Down | D-pad or left stick |
| Put on, take off, open | Enter | A / Cross |
| Back | Backspace or Esc | B / Circle |
| Search | Just type | |

All controls are in the [guide](docs/GUIDE.md#the-menu).

## If it doesn't open

- Check that `WardrobeFashion.asi` is straight in `vodka\mods` or VISE's `plugins` folder.
- Coming from 0.3.0 or older, delete `viper_wardrobe_fashion.dll` from `%LOCALAPPDATA%\VIper\mods`.
- Logs are in `%LOCALAPPDATA%\WardrobeFashion\mods`. If there are none, nothing loaded the file.

## Credits

What the mod knows about the game and how it works with it comes from these projects.

Under the GPL (3.0 or later):

- [KucaMeow's Appearance Menu](https://github.com/KucaMeow/viper-appearance-menu)
  ([store version](https://github.com/viper-mods/mod-appearance-menu)): reading the clothing list,
  loading NPC clothing sets, the steps for changing clothes and for becoming someone else, the names
  of the characters, and the camera distances. That mod also has body and face sliders and presets.
- [Modmee's Character Editor](https://github.com/Modmee/modmee-character-editor): how to move the
  camera on every frame.
- VIper's Better Outfit Layers: that the game lets a character wear several pieces of one kind.
- [VIper](https://github.com/viper-community/viper): the framework the mod is written with and which is
  built into the file, how to find and hook the running game, the list of what NPCs wear, and how to build
  a screen for this game.

Under the MIT license, which is at the top of `src/designs.txt`:

- [Kerosene](https://github.com/ACDevkit/Kerosene) by ACDevkit and its contributors: the
  [catalog](https://kerosene.gg/research/peds/wardrobe-catalog/) with the names and colors of Jason's
  and Lucia's clothes, and where the game keeps the list of all that somebody has on.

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

GPL-3.0-or-later. See `LICENSE`. If you pass the mod on, pass this source on with it.

## License

GPL-3.0 or later. See [LICENSE](LICENSE).
