# Leonida Fashion guide

[Back to the front page](../README.md)

## The menu

It has five sections:

- **Wardrobe**: what you wear now, your own outfits, what you wore lately, 15 categories of clothes and
  jewelry, and the game's complete outfits.
- **Brands**: the clothes, shoes and watches of 90 brands of the game, each brand with a page for each
  kind of thing it makes, and pages for Vice City, teams, street artists, cars and food.
- **Characters**: everyone in the game, and the way back to yourself.
- **Skin & body**: the shape of your body, skin tone, hair, beards, tattoos, makeup and nails.
- **Settings**: how clothes layer, the camera, clothes for big bodies, how the menu looks, and what is kept.

| | Keyboard | Controller |
|---|---|---|
| Open or close | F3 | Hold View + D-pad down; with several mods, pick this one |
| Move from icon to icon | Arrows, numpad 8, 2, 4 and 6 | D-pad or left stick |
| Another tab | Ctrl+Left and Right | LB and RB / L1 and R1 |
| Another color or style | Shift+Left and Right | LT and RT / L2 and R2 |
| Less or more, on a slider or a choice in a list | Left and Right | D-pad left and right |
| Put on, take off, open | Enter | A / Cross |
| Take off the highlighted piece | Delete | X / Square |
| Back | Backspace or Esc | B / Circle |
| Search | `/`, Ctrl+F, or just type | Y / Triangle, then pick letters |
| A page up or down | Page Up, Page Down | |
| Next part of the body, or one back | Tab, Shift+Tab | Press the right stick |
| See the other side | Insert | |
| Turn the camera | Numpad 7 and 9, or [ and ] | Right stick |
| Move the camera up and down | Ctrl+Up and Down | |
| Zoom | Home and End | Right stick |

The buttons at the bottom of the menu are those of whatever you used last: the keyboard, an Xbox or a PlayStation
controller. **Buttons shown** in the settings picks one for good.

While the letters are there, the D-pad goes from letter to letter, A or Cross types, X or Square erases, Y or
Triangle makes a space, and B or Circle goes to what was found.

### How it is sorted

A category has a page for each kind of piece, and a kind has one for each type:

- **Shoes**: high tops, low tops, sneakers, runners, slip-ons, dress shoes, sandals, slides, flip-flops
- **T-shirts**: plain, graphic, brands, Vice City & Leonida, racing, teams, jerseys, polo shirts, long
  sleeve and more
- **Hoodies**: pullover, zip-up, cropped; and so on for pants, jackets, hats, hair, jewelry

It is one store: what Jason and Lucia can buy in the game and what only NPCs wear are on the same pages. What
has a real name in the game comes first, then the rest by what it looks like.

- **One icon is one design.** Shift with Left and Right goes through its colors and styles; the line under the
  icons says how many there are. The game has no designs for what only NPCs wear: there, everything with the same
  shape is one icon, with each color once. If that is the shape of one of Jason's or Lucia's designs, it is one more
  color of it. Hundreds of plain hats in slightly different colors are a few icons that way. The ones the
  menu leaves out are found by their hash.
- **It follows who you play.** With **Only what fits my character** on, Jason has clothes cut for men and
  Lucia has those cut for women, and so do the people you turn into. Jewelry, glasses, hats and bags don't
  lie on the body, so both have all of them. Where the game has one version for him and one for her, each
  gets their own.
- **Color** is the first icon of a longer list. Shift with Left and Right on it shows only what there is in black,
  red, gold and so on.
- **Show clothes for** in the settings:

| | |
|---|---|
| **Usual bodies** (at first) | Everything for bodies like Jason's and Lucia's. |
| **Big bodies too** | Adds pages called For big bodies. Those clothes are made for very heavy people and stand off everyone else, so they are for body mods. |

Tattoos, makeup and nails always show: they fit everyone. Clothes made for children are in none of the
lists.

### Brands

The game doesn't have real brands but its own, and many of them are a joke about a real one. A brand's page
says which one players and the press see in it, like Nike for Eris, and typing `nike` finds Eris too.
31 of the 90 have such a note. It is their reading, not something the game says; the sources are at the
top of `src/brands.rs`. The brand of a piece comes from the name the game sells it under. What only
NPCs wear has no name in the game, so its brand is known only where it has the same logo on it as something
with a name. That is so for 248 pieces up to now. Many others, also some with a logo you can read, are not on
their brand's page yet.

The pictures and the lettering of the brands are drawn for this mod. They are neither the game's logos nor
those of real companies.

### Names and types

The mod goes by names, not by pictures. The type comes from the design's name, from what the game's
data says about it, and from the file name of its 3D model, which also tells whose body it is made for and
often how it is cut: baggy jeans, a hoop earring, an open jacket. A few pieces say nothing about themselves;
those are under **Others**. A few names were given by looking at the piece, like the skeleton jacket by
Bigness; they are in `tools/seen.txt`. Jewelry of story characters and celebrities has their name in front, like "Kodak
Black: Big pendant necklace". Typing a name finds the rest of what they wear, too, and their tattoos.

### My outfits

**My outfits** on the first page saves everything you have on, tattoos and hair too, as Outfit 1, 2, 3 and
so on. Scroll over one and you see it on your character. Open it to put on all of it or only the clothes, to
give it a name, to save what you wear now over it, or to delete it. Each character has their own.

**Recently worn** below it has the last pieces you put on, the newest first, also those you took off again.

### Body shape

**Skin & body → Body shape** has a slider for weight and one for muscle, and ready-made bodies: skinny,
fit, strong, huge, curvy, chubby, heavy. Under them are sliders for chest, belly, hips, legs, arms and back. Left and Right
move one, Enter puts it back in the middle, and **Back to your own body** does that with all of them. The
shape is kept for each character and goes with every outfit.

### Tattoos of anyone

**Skin & body → Tattoos → By character** has 1,480 people of the game who have tattoos, story characters
first. Pick one and put on **All of their tattoos**, or only some. One full set is on at a time: the next
one takes it off, along with other tattoos that cover the whole body. Single tattoos stay and add up.

### Trying on

Rest on a piece for a moment and your character wears it. Scroll on and it is gone again. What you
have on stays on until the next piece has loaded, so you are not left naked in between. Pieces that
only NPCs wear have to be loaded first: the card says so.

- **Enter** keeps it on. Enter again takes it off.
- **Shift with Left and Right** goes through its colors and styles, which show right away too. The card says which
  one you see, like "3 of 14".
- The card at the bottom right says what will come off, and whether the piece goes well with what you
  wear.
- A few pieces have nothing to show on your character. The mod notices, puts your clothes back and
  says so in the menu.

It works on foot. In a vehicle, in a cutscene or when you are down, the menu still opens, but nothing
is tried on and the camera stays where it is. Turn it off with **Try on while scrolling**.

### How the menu looks

All of this is in the settings:

- **Menu look** is **Color** or **Clear glass**, which has no colors at all and lets more of the game through.
- **Menu size** is small, medium or large. Large is as high as the screen.
- **Liquid Glass** makes the glass clearer or darker.
- **Moving background** lets big soft lights move slowly behind the glass.
- **Menu sounds** has three sets, and Off.

### Pictures on the icons

With **Pictures on the icons** in the settings, each piece shows on your character instead of its icon. It is off at
first. As soon as a piece is on your character and the camera stands still, the mod takes a small picture of it, and
from then on that is its icon.

- **Take pictures of these**, at the end of a list, takes all that are missing there. Any key stops it. It is one step
  up from the first icon.
- **Take all pictures again** in the settings starts over, for when your character looks different now.

The mod copies only the part of the game's window that your character is in, and only while the game is in front. The
pictures are files of about 7 KB in `viper-wardrobe-fashion\pictures`, beside the settings, and stay on your PC.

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
the clothes you see the whole body. For grills it goes up to the mouth, and your character parts the lips over
closed teeth, like for a picture: Jason, Lucia and every other adult. **Show teeth while picking grills** in the
settings turns that off.

**Smooth camera** moves it on every frame the game draws, so it is as smooth as your frame rate. The mod
changes two places in the game's code for that while the menu is open, and changes them back when it
closes. Modmee's Character Editor and VODKA's first-person view change the same part of the game; they
work side by side. If the picture ever flickers, turn it off: the camera then moves in small steps,
about 30 a second. If the game closes while the smooth camera starts, it is off the next time.

Each time the menu closes, the log says how many pictures a second there were while the camera moved
and while it stood still.

### Search

Press `/` (Y or Triangle on a controller) or just type. On the first page that searches everything, in a category only
that one:

- names and brands: `canvas high tops`, `vintage t-shirt`, `eris`, `nike`
- colors, styles and kinds: `red hoodie`, `black cowboy hat`, `neck tattoo`, `gold ring`
- everyday words: `heels`, `sweater`, `joggers`, `ski mask`, `gray beanie`, `chain`
- a hash: `0x3E26467A` (use the number row; the numpad moves from icon to icon)
- in Characters, a name or a job: `raul`, `police`, `nurse`, `dog`

A list shows at most 2,500 pieces; a search finds the rest.

## Characters

2,432 people and 261 animals, with their own face, skin, tattoos and clothes. Child characters are left out.
Enter opens somebody's page:

- **Make Jason look like them** (or Lucia): their face, hair, body and clothes on Jason, who stays Jason in the
  story, with his money, his voice and his way of moving.
- **Only their face** or **Only their body**: the rest stays as it is.
- **Which of their looks**: many people have several, often with another face.
- **Play as them instead** turns you into that person altogether. With animals, Enter does that right away.

What you took stays on after loading and after a restart, until you choose **Jason's own face**, **body** or both
at the top of the page. Not everything fits everybody:

- **From big people** you get the face and the hair. Their body is too big for the bones of Jason and Lucia.
- **Between a man and a woman** only the face goes over. It moves to the height of the other body by itself;
  **Height of the face** moves it a little more, up or down. The game has every face only once, so while Lucia has
  a man's face, he has it too low himself if you meet him. For the same reason Jason and Lucia can't have each
  other's.
- If the game doesn't show a face, your own comes back by itself.

When you play as somebody:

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
dying and switching between Jason and Lucia. If the game drops a piece, your hair or your beard later on,
like after a cutscene or in a lot of traffic, that goes back on within a few seconds. **Bring my clothes
back** has three ways:

| | |
|---|---|
| **After loading** (at first) | They come back once after each loading. The game's own wardrobe works as always. |
| **Always** | Also when the game changes your clothes while you play. If it insists three times, it wins until the next loading. |
| **Off** | They last until the next loading. |

**When you switch.** Take somebody's look or turn into somebody, and what you wear stays on, as far as it is made
for that body: someone of the other sex or with a big body keeps their own clothes and gets your hats, jewelry and
glasses. Turn off **Keep my clothes on when I switch** to get their clothes with them.

With the first two, clothes you change in the game's own wardrobe or in a shop are replaced by the
kept ones after the next loading. To keep them, open the menu and choose **Keep what I wear now**. Jason
and Lucia's face and wounds are always the story's, unless you gave them somebody else's face.

If something is missing or looks wrong, **Repair my look now** loads and puts on everything again.
**Put everything back** returns to what you wore before your first change. **Forget what is kept** stops
keeping both characters and clothes.

### Categories

| Category | Pieces | What is in it |
|---|---:|---|
| Tops | 8,119 | T-shirts, shirts, tank tops, hoodies, sweatshirts |
| Jackets & coats | 1,157 | Jackets, coats, gilets, vests |
| Pants, shorts & skirts | 5,698 | Pants, shorts, skirts, leggings |
| Dresses & full outfits | 905 | Dresses, full-body outfits, bodysuits, costumes |
| Underwear & swimwear | 2,314 | Bras, underwear, swimsuits |
| Shoes, boots & socks | 4,839 | Shoes, boots, socks |
| Hats & headwear | 4,467 | Hats, bandanas, helmets, headphones, wigs |
| Hair | 3,658 | Hairstyles, hair colors, body hair |
| Beards, brows & lashes | 3,161 | Beards, mustaches, stubble, eyebrows, eyelashes |
| Tattoos | 5,226 | Arms, hands, torso, back, neck, face, legs, whole body |
| Jewelry & watches | 2,864 | Necklaces, watches, rings, bracelets, piercings, grills |
| Glasses & goggles | 3,502 | Sunglasses, glasses, goggles |
| Masks & face wraps | 652 | Masks, face wraps |
| Gloves | 289 | Gloves |
| Bags & backpacks | 143 | Backpacks |
| Belts, ties & suspenders | 305 | Belts, buckles, ties, suspenders |
| Makeup | 1,886 | Lipstick, eyeliner, eyeshadow, blush |
| Nails | 437 | Fingernails, toenails |
| Armor & holsters | 217 | Body armor, holsters, loadouts |
| Badges, patches & extras | 238 | Badges, patches, pins, aprons, towels |

That is what the mod lists for game version 1.0.2.1: about 50,000 pieces, with every color of a design
counted as one. 417 of them are for big bodies. The menu shows about 8,400 icons for Jason and as many for Lucia,
because all colors of a design share one and the other body's clothes are hidden.

## The hash files

On its first start, and whenever you choose **Save the hash files** in the settings, the mod writes 22 text files
to `%LOCALAPPDATA%\LeonidaFashion\mods\viper-wardrobe-fashion\hashes\`: one per category, `outfits.txt`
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
  sells it under. The rest is named after what the game's data and file names say about it: cut, color,
  material, style, kind. They don't say what a tattoo shows, so those of NPCs have a number; **By character**
  finds them by who has them.
- **What is left out:** about 11,000 pieces: heads, bodies, skin, wounds and dirt, which are not
  clothing or styling, and everything made for children.
- **If the mod's own screen doesn't load,** the same menu appears in VIper's look, with a page for the
  styles of a piece.
- **After a game update,** the mod may say that this version isn't supported yet. It checks the game's
  code before it reads or calls anything, and does nothing if that has changed.
- **If something goes wrong,** two logs say why. They are in `%LOCALAPPDATA%\LeonidaFashion\mods`:
  `viper-wardrobe-fashion-loader.log` is about the start, `viper-wardrobe-fashion.log` about the mod
  itself. If neither is there, nothing loaded the file: check the folder and **Native mods**. Settings are in `viper-wardrobe-fashion\settings.toml`,
  and what is kept is in `store.txt` next to it. With the game closed, you can delete either one to start
  over.

## With VIper

The file works next to [VIper](https://github.com/viper-community/viper) as it is, whatever other mods
VIper runs. If VIper has a copy of the mod as well (`viper_wardrobe_fashion.dll` in
`%LOCALAPPDATA%\VIper\mods`), the newer of the two runs. The settings and looks which that copy has kept
for you are copied into this mod's own folder at the first start, so you can take it out of VIper, or
VIper off your PC, and lose nothing.

`viper_wardrobe_fashion.dll` is the same mod for VIper alone. It is in the zip and in the VIper marketplace. It works
only in `%LOCALAPPDATA%\VIper\mods`; in `vodka\mods` nothing starts it.

## Tested

**What was tried in the real game** (version 1.0.2.1, VODKA 0.9.2, one PC, VIper switched off): v0.6.0, an
hour before its last changes, with Jason. The looks saved under the old name came along, his hair, a necklace
and Kodak Black's chain stayed on, the sliders and ready-made bodies changed his shape, he wore the tattoos of
three characters and then had his own again, and a saved outfit came back whole: 37 of 37 pieces. Lucia tried
on dresses. The game kept 60 pictures a second with the menu open. An early build of v0.6.1 passed a shorter
test. In v0.8.0 the menu of that time and somebody else's look worked, but the character flickered when clothes changed.
v0.9.0 was played with Modmee's Character Editor beside it: somebody else's look didn't last there, and chains got
lost with a gun on the shoulder. **What has only passed the automatic checks so far:** all that is new in v0.9.6,
which is the glass menu, the buttons for controllers, the search with letters, the sounds, and the fixes for those
two losses. Also the start in LARP More Better 0.9, which was tried on a stand-in for the game, clothes that stay on
after rides, missions and the wheel, the message while you carry loot, getting dressed out of bed, the camera beside
walls, and saved outfits after a restart.
Earlier versions: v0.5.1 kept Lucia's underwear on, v0.5.0 also loaded from VISE's `plugins` folder and turned
Jason into Lucia, and v0.4.1 kept six necklaces, two watches and a T-shirt under a hoodie on together. Other
mods that dress or swap the player than Modmee's were not tried together with this one.
