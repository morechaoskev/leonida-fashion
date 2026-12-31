//! Leonida Fashion: every clothing item, hairstyle, tattoo, piece of jewelry and hat in the game,
//! sorted into categories in a menu of its own, tried on while you scroll. **F3** opens it.
//!
//! The hashes come from the game's own clothing list ([`catalog`]) and from VIper's index of the
//! pieces that only NPCs wear ([`sets`]). [`wardrobe`] names and sorts them and knows what goes over
//! what ([`layers`], [`fit`]); [`dress`] puts them on. [`people`] turns the player into someone else
//! and [`keeper`] makes all of it last. [`menu`] shows it, with its own screen ([`panel`]) and
//! camera ([`camera`]), and [`dump`] saves the hashes as text files.

// There is no Rust standard library inside the game: `core` and `alloc` only.
#![cfg_attr(not(test), no_std)]
#![cfg_attr(test, allow(dead_code))]

extern crate alloc;

mod bed;
mod body;
mod bones;
mod brands;
mod camera;
mod catalog;
mod closet;
mod cuts;
mod designs;
mod dress;
mod dump;
mod fast;
mod fit;
mod gpu;
mod guise;
mod hotkey;
mod icons;
mod inputs;
mod keeper;
mod kinds;
mod known;
#[cfg(feature = "watch")]
mod lab;
mod layers;
mod lift;
mod menu;
mod models;
mod mouth;
mod names;
mod notice;
mod npcs;
mod owners;
mod tattoos;
mod pages;
mod palettes;
mod panel;
mod people;
mod photos;
#[cfg(all(windows, target_arch = "x86_64"))]
mod place;
mod rules;
mod search;
mod sets;
mod settings;
mod shelves;
mod shot;
mod smooth;
mod sounds;
#[cfg(feature = "watch")]
mod snapshot;
#[cfg(feature = "watch")]
mod survey;
#[cfg(all(feature = "asi", not(test)))]
mod standalone;
mod views;
mod wardrobe;
mod words;

use alloc::format;
use alloc::rc::Rc;
use alloc::string::{String, ToString};
use core::cell::{Cell, RefCell, RefMut};

use viper::items::Item;
use viper::{Button, Flow, Game, GameEvent, Key, Mod};

use body::Body;
use camera::Studio;
use closet::Closet;
use dress::{Answer, Dresser};
use guise::Guise;
use keeper::Keeper;
use layers::Mode;
use mouth::Mouth;
use panel::Panel;
use people::People;
use photos::Photos;
use settings::Settings;
use wardrobe::Wardrobe;

// Generates the entry point VIper calls; `register` runs once when the mod loads.
#[cfg(not(test))]
viper::register!(register);

// What the launcher reads from the DLL to give the menu its key.
viper::buttons! {
    menu {
        name: "Open the wardrobe",
        description: "Try on every clothing item, hairstyle, tattoo, piece of jewelry and hat, or become someone else.",
        defaults: ["F3"],
        primary: true,
    }
}

/// This version as one number (see [`STANDALONE_VERSION`]).
const VERSION: u32 =
    number(env!("CARGO_PKG_VERSION_MAJOR")) << 20 | number(env!("CARGO_PKG_VERSION_MINOR")) << 10 | number(env!("CARGO_PKG_VERSION_PATCH"));

const fn number(text: &str) -> u32 {
    match u32::from_str_radix(text, 10) {
        Ok(n) => n,
        Err(_) => 0,
    }
}

/// When the file that runs without VIper meets VIper's copy of this mod, the newer one runs.
#[cfg(not(test))]
#[unsafe(no_mangle)]
#[used]
pub static STANDALONE_VERSION: u32 = VERSION;

/// The `.asi` build: this mod in one file that runs without VIper.
#[cfg(all(feature = "asi", not(test)))]
const STANDALONE: standalone::Standalone = standalone::Standalone {
    name: "LeonidaFashion",
    was: Some("WardrobeFashion"),
    package: env!("CARGO_PKG_NAME"),
    dll: "viper_wardrobe_fashion.dll",
    version: VERSION,
    slot: 0x70,
};

/// The menu's name in `[keys]` and its default key.
const MENU: &str = "menu";
const MENU_KEY: &str = "F3";
/// How long after the start the list is read, and how long between tries if that fails: the game is
/// busy right after loading.
const READ_EVERY_MS: u64 = 3_000;
/// How often the start tries to read it.
const READ_TRIES: u32 = 20;
/// How often the height of a borrowed face is looked at.
const LEVEL_MS: u64 = 100;
/// How long after the menu the camera's change to the game's code goes.
const CAMERA_BACK_MS: u64 = 800;

/// Has VIper act on every step of the game.
///
/// The game runs the code that VIper sits in about 30 times a second, each time on one of some eight
/// threads. VIper stays with the first of them, so it acts 3 or 4 times a second. It tells them apart by
/// asking Windows, through a list of its own in this file, and with this answer they are all one. Two
/// of them can't act at once: VIper has a lock for that.
#[cfg(not(test))]
fn act_on_every_step() {
    extern "system" fn same() -> u32 {
        1
    }
    static SAME: extern "system" fn() -> u32 = same;
    let place = viper_rt::layout::Imp::GET_CURRENT_THREAD_ID as usize;
    // SAFETY: a number in this file's own list, which nothing reads while the mod registers.
    unsafe {
        let to = (&raw mut VIPER_LINK.imports).cast::<u64>().add(place);
        if viper_rt::sys::query(to as usize).is_some_and(|r| r.writable()) {
            to.write_volatile(&raw const SAME as u64);
        }
    }
}

fn register(m: &mut Mod) {
    #[cfg(not(test))]
    act_on_every_step();
    #[cfg(all(feature = "asi", not(test)))]
    standalone::before_register();
    m.description("Every clothing item, hairstyle, tattoo, piece of jewelry and hat in the game, tried on while you scroll. Also turns you into any character.");
    let app = App::default();
    let button = Button::new(MENU, "Open the wardrobe")
        .description("Try on every clothing item, hairstyle, tattoo, piece of jewelry and hat, or become someone else.")
        .default_key(Key::F3)
        .primary();
    m.button_menu(button, menu::Handler::new(app.clone()));

    let key = m.key_setting(MENU).unwrap_or(MENU_KEY).to_string();
    let start = app.clone();
    m.on_start(move |g| {
        start.start(g, &key);
        Ok(())
    });
    let bodies = app.clone();
    m.on_game_event(move |g, event| {
        if matches!(event, GameEvent::PlayerSpawned { .. } | GameEvent::PlayerModelChanged { .. }) {
            bodies.0.keeper.new_body(g);
            bodies.0.people.new_body(g);
            bodies.0.guise.new_body(g);
        }
        Ok(())
    });
    let settings = app.clone();
    m.on_config_reload(move |c| {
        settings.set_key(c.get(hotkey::SETTING).unwrap_or(MENU_KEY));
        settings.0.stale.set(true);
    });
    // Leave nothing behind when a rebuilt copy replaces this one.
    m.on_unload(move |g| {
        app.studio().stop_now(g);
        app.mouth().release(g);
        app.photos().release(g);
        smooth::remove();
        bones::remove();
        palettes::remove();
        app.panel().release(g);
        let mut worn = app.dresser().release(g);
        worn.extend(app.people().release(g));
        worn.extend(app.guise().release());
        sets::release(&worn);
        // The next copy couldn't tell the main characters' own models from these.
        g.restore_all_models();
        Ok(())
    });
}

/// What the menu and the timers share.
#[derive(Clone, Default)]
pub struct App(Rc<Shared>);

#[derive(Default)]
struct Shared {
    wardrobe: RefCell<Rc<Wardrobe>>,
    dresser: Dresser,
    people: People,
    keeper: Keeper,
    guise: Guise,
    body: Body,
    mouth: Mouth,
    photos: Photos,
    closet: Closet,
    settings: Cell<Settings>,
    /// The player edited the settings outside the menu.
    stale: Cell<bool>,
    /// What opens the menu, as the settings have it.
    key: RefCell<String>,
    panel: RefCell<Panel>,
    studio: RefCell<Studio>,
    /// Whether the smooth camera worked when it was tried last: once is enough if it doesn't here.
    smooth_works: Cell<Option<bool>>,
    /// How often the menu was opened.
    openings: Cell<u32>,
    /// How many hash files are written, while they are being saved.
    saving: Cell<Option<usize>>,
    pace: Pace,
    #[cfg(feature = "watch")]
    lab: lab::Lab,
}

/// How many ticks a second there are, for the log.
#[derive(Default)]
struct Pace {
    last: Cell<u64>,
    /// Since when it counts, and how many there were.
    from: Cell<u64>,
    ticks: Cell<u64>,
}

impl Pace {
    const COUNT_MS: u64 = 3_000;

    fn tick(&self, now: u64) {
        self.ticks.set(self.ticks.get() + 1);
        let ms = now.saturating_sub(self.from.get());
        if ms >= Self::COUNT_MS {
            self.last.set(self.ticks.replace(0) * 1000 / ms);
            self.from.set(now);
        }
    }
}

/// The name the game shows for a hash, if it has one the menu can draw.
fn game_name(g: &Game<'_>, hash: u32) -> Option<String> {
    let name = g.item_info(Item::from_hash(hash)).and_then(|i| i.name).or_else(|| g.text(hash))?;
    let name = name.trim();
    (!name.is_empty() && viper::menu::drawable(name)).then(|| name.to_string())
}

impl App {
    /// The settings, what was kept, and the first read of the list.
    fn start(&self, g: &Game<'_>, key: &str) {
        self.set_key(key);
        let mut settings = Settings::load(g);
        if keeper::SMOOTH_CAMERA.has_failed(g) {
            settings.smooth_camera = false;
            if let Err(e) = settings.save(g) {
                viper::log!("can't save the settings: {e}");
            }
            dress::tell(g, "the game closed when the smooth camera started, so it is off now. You can turn it on again in the settings");
        }
        if keeper::LAYERS.has_failed(g) {
            settings.layering = Mode::One;
            if let Err(e) = settings.save(g) {
                viper::log!("can't save the settings: {e}");
            }
            dress::tell(
                g,
                "the game closed when a second piece of one kind went on, so Layering is One per spot now. You can change it in the settings",
            );
        }
        if keeper::MOUTH.has_failed(g) {
            settings.show_teeth = false;
            if let Err(e) = settings.save(g) {
                viper::log!("can't save the settings: {e}");
            }
            dress::tell(g, "the game closed when your character showed the grills, so that is off now. You can turn it on again in the settings");
        }
        if keeper::PICTURES.has_failed(g) {
            settings.pictures = false;
            if let Err(e) = settings.save(g) {
                viper::log!("can't save the settings: {e}");
            }
            dress::tell(g, "the game closed at the first picture for the names, so they are off now. You can turn them on again in the settings");
        }
        self.apply(settings);
        viper::log!("layering: {}, several of one kind: {}", settings.layering.name(), self.0.dresser.is_adding());
        let me = self.clone();
        g.every(1, move |g| {
            sets::tick();
            me.0.pace.tick(g.now_ms());
            me.0.body.tick(g);
            Ok(Flow::Continue)
        });
        #[cfg(feature = "watch")]
        {
            dress::watch(g, &self.0.dresser);
            bed::watch(g);
            lab::start(g, self);
        }
        self.0.dresser.set_outfits(self.0.keeper.outfits());
        self.0.keeper.start(g, &settings);
        self.0.guise.start(g);
        self.0.body.start(g);
        self.panel().load(g);
        let me = self.clone();
        g.every(LEVEL_MS, move |g| {
            me.0.guise.level(g);
            Ok(Flow::Continue)
        });
        let me = self.clone();
        g.every(keeper::EVERY_MS, move |g| {
            let s = &me.0;
            if s.stale.take() {
                me.settings_changed(g, Settings::load(g));
            }
            bones::report();
            palettes::report();
            s.people.tick(g);
            s.keeper.tick(g, &s.settings.get(), &me.wardrobe(), &s.people, &s.dresser, &s.guise);
            s.photos.look(g);
            s.photos.tidy(g);
            Ok(Flow::Continue)
        });
        self.start_reading(g, key);
    }

    /// The first read, and the hash files if they are not there yet. It tries for a minute; after
    /// that, opening the menu reads the list.
    fn start_reading(&self, g: &Game<'_>, key: &str) {
        let (me, key, mut tries) = (self.clone(), key.to_string(), 0);
        g.every(READ_EVERY_MS, move |g| {
            if me.wardrobe().is_empty() {
                if let Err(why) = me.read(g) {
                    tries += 1;
                    if tries < READ_TRIES {
                        return Ok(Flow::Continue);
                    }
                    viper::log!("the clothing list can't be read: {why}");
                    return Ok(Flow::Stop);
                }
            }
            if !g.mod_files(dump::FOLDER)?.iter().any(|f| f.name == dump::LAST) {
                me.save_files(g, false);
            }
            let ready = format!("Leonida Fashion is ready. Press {key} to open it.");
            #[cfg(feature = "watch")]
            let ready = lab::ready(ready);
            g.notify(&ready)?;
            Ok(Flow::Stop)
        });
    }

    pub fn wardrobe(&self) -> Rc<Wardrobe> {
        self.0.wardrobe.borrow().clone()
    }

    /// How many times a second the mod acts.
    pub fn pace(&self) -> u64 {
        self.0.pace.last.get()
    }

    #[cfg(feature = "watch")]
    pub fn lab(&self) -> &lab::Lab {
        &self.0.lab
    }

    pub fn dresser(&self) -> Dresser {
        self.0.dresser.clone()
    }

    pub fn people(&self) -> People {
        self.0.people.clone()
    }

    pub fn keeper(&self) -> Keeper {
        self.0.keeper.clone()
    }

    pub fn guise(&self) -> Guise {
        self.0.guise.clone()
    }

    pub fn closet(&self) -> Closet {
        self.0.closet.clone()
    }

    pub fn body(&self) -> Body {
        self.0.body.clone()
    }

    pub fn mouth(&self) -> &Mouth {
        &self.0.mouth
    }

    pub fn photos(&self) -> &Photos {
        &self.0.photos
    }

    pub fn panel(&self) -> RefMut<'_, Panel> {
        self.0.panel.borrow_mut()
    }

    pub fn studio(&self) -> RefMut<'_, Studio> {
        self.0.studio.borrow_mut()
    }

    pub fn settings(&self) -> Settings {
        self.0.settings.get()
    }

    /// The key that opens the menu; the first one if there are several.
    pub fn key(&self) -> String {
        self.0.key.borrow().split(',').next().unwrap_or("").trim().to_string()
    }

    pub fn set_key(&self, key: &str) {
        *self.0.key.borrow_mut() = key.to_string();
    }

    pub fn change_settings(&self, g: &Game<'_>, change: impl FnOnce(&mut Settings)) -> Answer {
        let mut s = self.0.settings.get();
        change(&mut s);
        self.apply(s);
        s.save(g).map_err(dress::reason)
    }

    /// Goes by these settings from now on.
    fn apply(&self, s: Settings) -> Settings {
        self.0.dresser.set_adding(s.layering != Mode::One);
        self.0.settings.replace(s)
    }

    /// The settings were changed outside the menu.
    fn settings_changed(&self, g: &Game<'_>, new: Settings) {
        let old = self.apply(new);
        if old.keep_character != new.keep_character {
            self.0.keeper.set_keeping(g, new.keep_character, &self.0.people);
        }
        if !new.smooth_camera {
            smooth::remove();
        }
    }

    /// The menu opens: moves the camera on every frame from now on, if the game lets the mod do that.
    pub fn open_camera(&self, g: &Game<'_>) {
        self.0.openings.set(self.0.openings.get() + 1);
        self.0.keeper.opened(g.now_ms());
        #[cfg(feature = "watch")]
        self.0.lab.open.set(Some(g.now_ms()));
        let s = self.settings();
        if s.camera && s.smooth_camera && self.0.smooth_works.get() != Some(false) {
            self.smooth_camera(g);
        }
    }

    /// The menu has closed. The game gets its code back a moment later, when the camera is back
    /// too: another mod's camera may not work while it is changed.
    pub fn close_camera(&self, g: &Game<'_>) {
        let (me, opening) = (self.clone(), self.0.openings.get());
        #[cfg(feature = "watch")]
        self.0.lab.open.set(None);
        g.after(CAMERA_BACK_MS, move |_| {
            if me.0.openings.get() == opening {
                smooth::remove();
            }
            Ok(())
        });
    }

    /// Whether the camera can move on every frame from now on.
    pub fn smooth_camera(&self, g: &Game<'_>) -> bool {
        // It didn't close the game the first time, so there is no need for a note in the store.
        let works = match self.0.smooth_works.get() {
            Some(true) => smooth::install(),
            _ => keeper::SMOOTH_CAMERA.run(g, smooth::install),
        };
        self.0.smooth_works.set(Some(works));
        works
    }

    pub fn saving(&self) -> Option<usize> {
        self.0.saving.get()
    }

    /// Reads the whole list from the game. `Err` says why that didn't work.
    pub fn read(&self, g: &Game<'_>) -> Result<(), &'static str> {
        let found = catalog::read()?;
        let mut index = sets::index().unwrap_or_else(|| {
            viper::log!("the index of NPC clothes can't be read; the menu has only what the game lists now");
            sets::Index::default()
        });
        index.meet();
        let w = Rc::new(wardrobe::build(found, index, |hash| game_name(g, hash)));
        let t = w.totals;
        viper::log!("{} pieces ({} loaded now) and {} outfits; {} left out", t.listed, t.live, t.outfits, t.left_out);
        let [own, npc, big] = t.groups;
        viper::log!("{own} of Jason and Lucia, {npc} of NPCs, {big} for big bodies; {} loaded with an unknown model", t.strange);
        self.0.dresser.set_wardrobe(w.clone());
        *self.0.wardrobe.borrow_mut() = w;
        Ok(())
    }

    /// Saves the hash files, one at a time so that the game doesn't stutter.
    pub fn save_files(&self, g: &Game<'_>, tell: bool) {
        if self.saving().is_some() {
            return;
        }
        self.0.saving.set(Some(0));
        let (me, mut next) = (self.clone(), 0);
        g.every(40, move |g| {
            let w = me.wardrobe();
            let (name, text) = dump::file(&w, next);
            if let Err(e) = g.write_mod_file(&format!("{}/{name}", dump::FOLDER), text.as_bytes()) {
                me.0.saving.set(None);
                dress::tell(g, &dress::reason(e));
                return Ok(Flow::Stop);
            }
            next += 1;
            if next < dump::FILES {
                me.0.saving.set(Some(next));
                return Ok(Flow::Continue);
            }
            me.0.saving.set(None);
            viper::log!("{next} hash files saved");
            if tell {
                let n = names::count(w.totals.listed);
                let home = String::from_utf16_lossy(&viper_rt::sys::viper_dir());
                let home = dump::from_app_data(&home);
                g.notify(&format!("{n} hashes saved in {home}, folder mods\\{}\\{}.", env!("CARGO_PKG_NAME"), dump::FOLDER))?;
            }
            Ok(Flow::Stop)
        });
    }
}
