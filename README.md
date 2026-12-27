# Wardrobe Fashion

A mod by **morechaoskev** for GTA VI on PC, in one file that needs no other mod. **F3** opens a wardrobe
with every clothing item, hairstyle, tattoo, piece of jewelry and hat in the game, sorted like the game's
own: Jason's and Lucia's clothes first, by type (high tops, low tops, boots), one row per design with its
colors behind Left and Right. 90 brands have a page of their own. What you scroll over shows on your
character right away, the camera moves to that part of the body, and nothing is changed until you press
Enter. You can also turn into anyone in the game and stay that way. All the hashes are saved as text files.

**What was tried in the real game** (version 1.0.2.1, VODKA 0.9.2, one PC, VIper switched off): v0.5.0
loads from VODKA's `mods` folder and from VISE's `plugins` folder, and F3 opens the menu with both. Three
chains stayed on together, the brand pages open, Jason turned into Lucia, who then got women's clothes in
the menu and put on a dress, and Lucia turned into Drequan. The game kept 56 to 60 pictures a second with
the menu open. With v0.4.1, up to six necklaces, two watches (on the same wrist) and a T-shirt with a
hoodie over it stayed on together. Other mods that dress or swap the player were not tried together with
this one.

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

### With VIper

The file works next to [VIper](https://github.com/viper-community/viper) as it is, whatever other mods
VIper runs. If VIper has a copy of Wardrobe Fashion as well (`viper_wardrobe_fashion.dll` in
`%LOCALAPPDATA%\VIper\mods`), the newer of the two runs. The settings and looks which that copy has kept
for you are copied into this mod's own folder at the first start, so you can take it out of VIper, or
VIper off your PC, and lose nothing.

`viper_wardrobe_fashion.dll` is the same mod for VIper alone, as the VIper marketplace has it. It works
only in `%LOCALAPPDATA%\VIper\mods`; in `vodka\mods` nothing starts it.

## The menu

It has five sections:

- **Wardrobe**: what you wear now, 15 categories of clothes and jewelry, and the game's complete
  outfits.
- **Brands**: the clothes, shoes and watches of 90 brands of the game, each brand with a page for each
  kind of thing it makes, and pages for Vice City, teams, street artists, cars and food.
- **Characters**: everyone in the game, and the way back to yourself.
- **Skin & body**: skin tone, hair, beards, tattoos, makeup and nails.
- **Settings**: how clothes layer, whose clothes you see, the camera, and what is kept.

| | Keyboard | Controller |
|---|---|---|
| Open or close | F3 | Hold View + D-pad down; with several mods, pick this one |
| Move | Up and Down, numpad 8 and 2 | D-pad or left stick |
| Another section, on a first page | Left and Right | D-pad left and right |
| Another color or style, on a piece | Left and Right | D-pad left and right |
| Put on, take off, open | Enter | A / Cross |
| Take off the highlighted piece | Delete | A / Cross on it |
| Back | Backspace or Esc | B / Circle |
| 10 rows up or down | Page Up, Page Down | LB, RB |
| Search | Just type | |
| Next part of the body, or one back | Tab, Shift+Tab | Y / Triangle |
| See the other side | Insert | X / Square |
| Turn the camera | Numpad 7 and 9, or Ctrl+Left and Right | Right stick |
| Move the camera up and down | Ctrl+Up and Down | Right stick |
| Zoom | Home and End | Triggers |

### How it is sorted

A category has a page for each kind of piece, and a kind has one for each type:

- **Shoes**: high tops, low tops, sneakers, runners, slip-ons, dress shoes, sandals, slides, flip-flops
- **T-shirts**: plain, graphic, brands, Vice City & Leonida, racing, teams, jerseys, polo shirts, long
  sleeve and more
- **Hoodies**: pullover, zip-up, cropped; and so on for pants, jackets, hats, hair, jewelry

Those pages have what Jason and Lucia can own in the game, under its real name. What only NPCs wear is
at the end of each kind, on a page called **From NPCs** with types of its own.

- **One row is one design.** Left and Right go through its colors and styles; the row says how many
  there are. What NPCs wear has no designs: there, everything with the same shape is one row, with each
  color once. If that is the shape of one of Jason's or Lucia's designs, it is one more color in that
  row. Hundreds of plain hats in slightly different colors are a few rows that way. The ones the
  menu leaves out are found by their hash.
- **It follows who you play.** With **Only what fits my character** on, Jason has clothes cut for men and
  Lucia has those cut for women, and so do the people you turn into. What fits everyone, like most hats
  and glasses, always shows.
- **Color** is the first row of a longer list. Left and Right on it show only what there is in black,
  red, gold and so on.
- **Show clothes of** in the settings decides whose clothes you see:

| | |
|---|---|
| **NPCs too** (at first) | Jason's and Lucia's clothes, and what NPCs with bodies like theirs wear. |
| **Big bodies too** | Adds pages called For big bodies. Those clothes are made for very heavy people and stand off everyone else, so they are for body mods. |
| **Jason & Lucia** | Only the main characters' clothes. |

Tattoos, makeup and nails always show: they fit everyone. Clothes made for children are in none of the
lists.

### Brands

The game doesn't have real brands but its own, and many of them are a joke about a real one. A brand's row
says which one players and the press see in it, like Nike for Eris, and typing `nike` finds Eris too.
31 of the 90 have such a note. It is their reading, not something the game says; the sources are at the
top of `src/brands.rs`. The brand of a piece comes from the name the game sells it under, so clothes
that only NPCs wear have none.

The pictures and the lettering of the brands are drawn for this mod. They are neither the game's logos nor
those of real companies.

### Names and types

The mod goes by names, not by pictures. The type comes from the design's name, from what the game's
data says about it, and from the file name of its 3D model, which also tells whose body it is made for.
A few pieces say nothing about themselves; those are under **Others**.

### Trying on

Rest on a piece for a moment and your character wears it. Scroll on and it is gone again. What you
have on stays on until the next piece has loaded, so you are not left naked in between. Pieces that
only NPCs wear have to be loaded first: the row says so.

- **Enter** keeps it on. Enter again takes it off.
- **Left and Right** go through its colors and styles, which show right away too. The card says which
  one you see, like "3 of 14".
- The card at the bottom right says what will come off, and whether the piece goes well with what you
  wear.
- A few pieces have nothing to show on your character. The mod notices, puts your clothes back and
  says so in the menu.

It works on foot. In a vehicle, in a cutscene or when you are down, the menu still opens, but nothing
is tried on and the camera stays where it is. Turn it off with **Try on while scrolling**.

### Layers

**Layering** in the settings has three ways:

| | |
|---|---|
| **Smart** (at first) | A T-shirt goes under a shirt, a hoodie over both, a jacket over that. All jewelry adds up (chains, pendants, watches, rings, bracelets, piercings, grills), and so do tattoos. Two of the same layer swap, like two hoodies. |
| **Stack everything** | Nothing comes off when you put something on, as far as the game keeps both on. |
| **One per spot** | One piece for each spot, like in the game's own wardrobe. |

Two colors of one design always swap.

By itself, the game keeps one necklace on, not two: each kind of piece has a list of the kinds it
replaces, and whatever an outfit has too many of is left out. So for the moment in which your character
changes, the mod takes out of these lists what is in the way of your outfit, and then puts it back.
That is in the game's memory only; no file of the game is changed. If a piece comes off all the same,
the mod notices, keeps the one you chose last, says which two don't go together, and doesn't try that
pair again until you restart the game. If the game closes the very first time this is done, Layering is
**One per spot** the next time; you can change it back.

Before you press Enter, the card says "Layers well with", "May clip with" or "Will clip with" and
which piece it means. That is a guess: the game can't be asked. It comes from which pieces the game's
own outfits combine, which layer each one is on, and what each one covers. The try-on shows how it
really looks.

The game makes every watch for the left wrist, so a second one sits on the same wrist as the first.

A character can wear up to 36 pieces and 40 tattoos, among them 6 necklaces, 6 bracelets, 10 rings,
10 earrings and piercings, and 4 watches. With large clothes it can be less: many bring bones of their own, for a
hood or a skirt, and the game has room for 1,140 on one character. The mod counts them before it puts
anything on, and tells you when it would be too much.

### The camera

It moves to the part of the body you are choosing for: shoes, neck, back of the head. Turn it, raise
it and zoom as you like, or go through ten views with Tab. It keeps out of walls. On the first page of
the clothes you see the whole body.

**Smooth camera** moves it on every frame the game draws, so it is as smooth as your frame rate. The mod
changes two places in the game's code for that while the menu is open, and changes them back when it
closes. Modmee's Character Editor and VODKA's first-person view change the same part of the game; they
work side by side. If the picture ever flickers, turn it off: the camera then moves in small steps,
about 30 a second. If the game closes while the smooth camera starts, it is off the next time.

Each time the menu closes, the log says how many pictures a second there were while the camera moved
and while it stood still.

### Search

Type on the first page to search everything, or in a category to search only that one:

- names and brands: `canvas high tops`, `vintage t-shirt`, `eris`, `nike`
- colors, styles and kinds: `red hoodie`, `black cowboy hat`, `neck tattoo`, `gold ring`
- everyday words: `heels`, `sweater`, `joggers`, `ski mask`, `gray beanie`, `chain`
- a hash: `0x3E26467A` (use the number row; the numpad moves the selection)
- in Characters, a name or a job: `raul`, `police`, `nurse`, `dog`

A list shows at most 2,500 pieces; a search finds the rest.

## Characters

2,432 people and 261 animals, with their own face, skin, tattoos and clothes. Enter turns you into
one. Child characters are left out.

- **Be Jason again** (or Lucia) is at the top of the page. Your own face and clothes come back.
- **Their next outfit** goes through what the game dresses this character in.
- The wardrobe works for people too: change their hair, skin tone, tattoos and clothes.
- Animals can walk and run, but they can't wear clothes, drive or shoot.
- Get out of the vehicle first.

The game keeps names only for its story characters and some others. The rest are listed by what its
data says about them.

## What is kept

**Your character.** Whoever you turn into stays: after loading, dying, and starting the game again,
until you choose to be yourself. The mod has the game build Jason or Lucia as that character from the
start, so the switch doesn't show. Some limits:

- A mission that needs the real Jason or Lucia gets them. The mod tries three times, then waits for
  the next loading.
- If you turn into the other main character, that lasts until the next loading.
- If the game closes early twice in a row with a kept character, the mod stops keeping them and tells
  you, so that you can always get back into your game.

**Your clothes.** What you put on is remembered for each character, and comes back after loading,
dying and switching between Jason and Lucia. **Keep my clothes** has three ways:

| | |
|---|---|
| **After loading** (at first) | They come back once after each loading. The game's own wardrobe works as always. |
| **Always** | Also when the game changes your clothes while you play. If it insists three times, it wins until the next loading. |
| **Off** | They last until the next loading. |

With the first two, clothes you change in the game's own wardrobe or in a shop are replaced by the
kept ones after the next loading. To keep them, open the menu and choose **Keep what I wear now**. Jason
and Lucia's face and wounds are always the story's.

If something is missing or looks wrong, **Repair my look now** loads and puts on everything again.
**Put everything back** returns to what you wore before your first change. **Forget what is kept** stops
keeping both characters and clothes.

### Categories

| Category | Pieces | What is in it |
|---|---:|---|
| Tops | 8,100 | T-shirts, shirts, tank tops, hoodies, sweatshirts |
| Jackets & coats | 1,160 | Jackets, coats, gilets, vests |
| Pants, shorts & skirts | 5,640 | Pants, shorts, skirts, leggings |
| Dresses & full outfits | 892 | Dresses, full-body outfits, bodysuits, costumes |
| Underwear & swimwear | 2,313 | Bras, underwear, swimsuits |
| Shoes, boots & socks | 4,825 | Shoes, boots, socks |
| Hats & headwear | 4,687 | Hats, bandanas, helmets, headphones, wigs |
| Hair | 3,560 | Hairstyles, hair colors, body hair |
| Beards, brows & lashes | 3,114 | Beards, mustaches, stubble, eyebrows, eyelashes |
| Tattoos | 4,611 | Arms, hands, torso, back, neck, face, legs, whole body |
| Jewelry & watches | 2,864 | Necklaces, watches, rings, bracelets, piercings, grills |
| Glasses & goggles | 3,502 | Sunglasses, glasses, goggles |
| Masks & face wraps | 652 | Masks, face wraps |
| Gloves | 289 | Gloves |
| Bags & backpacks | 413 | Backpacks |
| Belts, ties & suspenders | 305 | Belts, buckles, ties, suspenders |
| Makeup | 1,644 | Lipstick, eyeliner, eyeshadow, blush |
| Nails | 438 | Fingernails, toenails |
| Armor & holsters | 217 | Body armor, holsters, loadouts |
| Badges, patches & extras | 237 | Badges, patches, pins, aprons, towels |

That is what the mod found in the running game (version 1.0.2.1): 49,463 pieces, with every color of a
design counted as one. 24,067 are for Jason and Lucia, 24,987 are what only NPCs wear and 409 are for big
bodies. The menu shows about 7,500 rows for Jason and as many for Lucia, because all colors of a design
share one and the other body's clothes are hidden.

## The hash files

On its first start, and whenever you choose **Save the hash files** in the settings, the mod writes 22 text files
to `%LOCALAPPDATA%\WardrobeFashion\mods\viper-wardrobe-fashion\hashes\`: one per category, `outfits.txt`
and `summary.txt`. Each line is one piece, with tabs in between, so the files open in Excel too:

| Hash | Name | Brand | Color | Place | Worn by | Made for | Styles | Game name | Comes with |
|---|---|---|---|---|---|---|---|---|---|
| `0x37579EFF` | Canvas High Tops | | Chocolate | Shoes / High tops | Jason & Lucia | man | `0x37579EFE` | | the game |
| `0x3E26467A` | Black army cap 1 | | Black | Hats / Army & hunting caps | NPCs | man | `0x44E21C90 0x1465A09B 0xE8CDDF6B` | | NPC model `0xB1F37F6DA0F3B21D` set `0x31979DC0` |

The first style is the default. "Comes with" says where the piece is loaded from: the game itself, or
an NPC's clothing set. "Game name" is empty where the game doesn't have one. The files of an older
version stay as they are until you save them again.

## Good to know

- **Not every name is a real one.** What Jason and Lucia can own mostly has the name and color the game
  sells it under. The rest, like NPC clothes and tattoos, is named after what the game's data says about
  it: color, material, style, kind. It doesn't say what a tattoo shows.
- **What is left out:** about 11,000 pieces: heads, bodies, skin, wounds and dirt, which are not
  clothing or styling, and everything made for children.
- **If the mod's own screen doesn't load,** the same menu appears in VIper's look, with a page for the
  styles of a piece.
- **After a game update,** the mod may say that this version isn't supported yet. It checks the game's
  code before it reads or calls anything, and does nothing if that has changed.
- **If something goes wrong,** two logs say why. They are in `%LOCALAPPDATA%\WardrobeFashion\mods`:
  `viper-wardrobe-fashion-loader.log` is about the start, `viper-wardrobe-fashion.log` about the mod
  itself. If neither is there, nothing loaded the file: check the folder and **Native mods**. Settings are in `viper-wardrobe-fashion\settings.toml`,
  and what is kept is in `store.txt` next to it. With the game closed, you can delete either one to start
  over.

## Building

```sh
rustup target add x86_64-pc-windows-msvc
./build-asi.sh                                          # target/WardrobeFashion.asi
cargo test --target x86_64-unknown-linux-gnu --locked   # or your own system's target
```

It builds on Windows (in Git Bash), macOS and Linux. `cargo build --release --locked` makes the DLL for
VIper instead: `target/x86_64-pc-windows-msvc/release/viper_wardrobe_fashion.dll`.

| File | What it does |
|---|---|
| `src/catalog.rs` | reads the game's clothing list |
| `src/sets.rs` | reads VIper's index of NPC clothes and loads their clothing sets |
| `src/kinds.rs`, `src/shelves.rs` | which category each kind of piece belongs to |
| `src/designs.rs`, `src/designs.txt` | the types (high tops, low tops), and the names and colors of Jason's and Lucia's clothes |
| `src/models.rs`, `src/models.txt` | the body and the shape each 3D model is made for |
| `src/brands.rs`, `src/icons.rs` | the brands, and which picture a row has |
| `src/names.rs`, `src/words.rs` | names all other pieces from their color, material and style |
| `src/wardrobe.rs`, `src/search.rs` | sorts everything into pages, and the search |
| `src/layers.rs`, `src/fit.rs` | what goes over what, and whether it may clip |
| `src/dress.rs`, `src/fast.rs` | changes the player's clothes and tries them on |
| `src/rules.rs` | keeps the game from leaving out pieces of an outfit: a second chain, one more ring |
| `src/bones.rs`, `src/palettes.rs`, `src/place.rs` | make room for all that many clothes move with |
| `src/notice.rs` | messages in the menu |
| `src/lab.rs`, `src/snapshot.rs` | only for tests in the game (`--features watch`); not in the file you install |
| `src/people.rs`, `src/npcs.rs` | turns the player into someone else; the list of characters |
| `src/keeper.rs`, `src/settings.rs` | what is kept, and the settings |
| `src/camera.rs`, `src/views.rs`, `src/inputs.rs` | the camera, its views, and its keys |
| `src/smooth.rs` | moves the camera on every frame the game draws |
| `src/standalone.rs` | starts the mod without VIper; only in `WardrobeFashion.asi` |
| `src/menu.rs`, `src/pages.rs`, `src/panel.rs` | the menu, its pages, and the mod's own screen |
| `src/dump.rs` | the hash files |
| `ui/` | the source of that screen, `src/wardrobe.gfx`: Haxe, fonts and icons |

`src/kinds.rs`, `src/designs.txt`, `src/models.txt` and `src/brands.rs` are written by the scripts in
`tools/`; each one says at its top what it reads. `src/wardrobe.gfx` is part of this source, so you don't
need to build it. To change the screen, edit the `.hx` files in `ui/` and run `ui/build.sh` (needs Haxe 4
and Python 3). `ui/make_art.py`, `ui/make_brands.py` and `ui/make_fonts.py` make its pictures, logos and
fonts.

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
and the list of the fonts are in `ui/licenses/`.

## License

GPL-3.0-or-later. See `LICENSE`. If you pass the mod on, pass this source on with it.
