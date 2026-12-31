# Building Leonida Fashion

[Back to the front page](../README.md)

```sh
rustup target add x86_64-pc-windows-msvc
./build-asi.sh                                          # target/LeonidaFashion.asi
cargo test --target x86_64-unknown-linux-gnu --locked   # or your own system's target
```

It builds on Windows (in Git Bash), macOS and Linux. `cargo build --release --locked` makes the DLL for
VIper instead: `target/x86_64-pc-windows-msvc/release/viper_wardrobe_fashion.dll`.

| File | What it does |
|---|---|
| `src/catalog.rs` | reads the game's clothing list |
| `src/sets.rs` | reads VIper's index of NPC clothes and loads their clothing sets |
| `src/kinds.rs`, `src/shelves.rs` | which category each kind of piece belongs to |
| `src/designs.rs`, `src/designs.txt`, `src/made_by.txt` | the types (high tops, low tops), the names and colors of Jason's and Lucia's clothes, and the brands of some that have no name |
| `src/models.rs`, `src/models.txt` | the body and the shape each 3D model is made for |
| `src/brands.rs`, `src/icons.rs` | the brands, and which icon a piece has |
| `src/names.rs`, `src/words.rs`, `src/cuts.rs`, `src/cuts.txt` | names all other pieces from their color, material and style, and from the file names of their models |
| `src/owners.rs` | who the story characters and celebrities are |
| `src/known.rs`, `src/known.bin`, `src/more.bin` | what a survey of the game found: pieces only the test models have, and pieces of NPCs that VIper's list doesn't have |
| `src/tattoos.rs`, `src/tattoos.bin` | who has which tattoos |
| `src/body.rs` | the shape of the body |
| `src/wardrobe.rs`, `src/search.rs` | sorts everything into pages, and the search |
| `src/layers.rs`, `src/fit.rs` | what goes over what, and whether it may clip |
| `src/dress.rs`, `src/fast.rs` | changes the player's clothes and tries them on |
| `src/rules.rs` | keeps the game from leaving out pieces of an outfit: a second chain, one more ring |
| `src/bones.rs`, `src/palettes.rs`, `src/place.rs` | make room for all that many clothes move with |
| `src/notice.rs` | messages in the menu |
| `src/lab.rs`, `src/snapshot.rs`, `src/survey.rs` | only for tests in the game (`--features watch`); not in the file you install |
| `src/people.rs`, `src/npcs.rs` | turns the player into someone else; the list of characters |
| `src/guise.rs` | puts somebody else's face, body or look on Jason or Lucia |
| `src/mouth.rs` | shows the teeth while you choose grills |
| `src/lift.rs`, `src/gpu.rs` | bring a man's face to the height of Lucia's, or a woman's to Jason's, and tell the graphics card |
| `src/keeper.rs`, `src/settings.rs`, `src/hotkey.rs` | what is kept, the settings, and the menu's key |
| `src/camera.rs`, `src/views.rs`, `src/inputs.rs` | the camera, its views, and its keys |
| `src/smooth.rs` | moves the camera on every frame the game draws |
| `src/standalone.rs` | starts the mod without VIper; only in `LeonidaFashion.asi` |
| `src/menu.rs`, `src/pages.rs`, `src/panel.rs` | the menu, its pages, and the mod's own screen |
| `src/sounds.rs`, `src/sounds.pcm` | the sounds of the menu |
| `src/photos.rs`, `src/shot.rs` | the pictures on the icons, and how one is taken |
| `src/dump.rs` | the hash files |
| `installer/` | what is in the zip beside the mod. `installer/pack.sh` makes the zip, `installer/test.ps1` tries the installer on made-up launchers |
| `ui/` | the source of that screen, `src/wardrobe.gfx`: Haxe, fonts and icons |

`src/kinds.rs`, `src/designs.txt`, `src/made_by.txt`, `src/models.txt`, `src/cuts.txt`, `src/brands.rs` and the `.bin` files
are written by the scripts in `tools/`; each one says at its top what it reads. `src/wardrobe.gfx` is part of this source, so you don't
need to build it. To change the screen, edit the `.hx` files in `ui/` and run `ui/build.sh` (needs Haxe 4
and Python 3). `ui/make_art.py`, `ui/make_brands.py` and `ui/make_fonts.py` make its pictures, logos and
fonts.
