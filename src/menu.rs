//! The menu as it runs: moving between the pages of [`crate::pages`], what Enter does, trying on
//! the highlighted piece, and what the mod's own screen and camera show meanwhile.
//!
//! VIper moves through the rows and says what was chosen. When something the rows show has changed
//! (clothes, the character, the hash files being saved), the page is made again.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use viper::appearance::Item;
use viper::menu::{Event, Input, Menu, MenuHandler, Page, Row};
use viper::{Game, Result};
use viper_rt::sys;

use crate::designs::Tint;
use crate::dress::{self, sentence, Answer, Part, Phase, Pick};
use crate::fit::{self, Verdict};
use crate::icons::{self, Icon};
use crate::hotkey;
use crate::inputs::{Inputs, Moves};
use crate::keeper::Saved;
use crate::layers::Mode;
use crate::names::{capital, clip};
use crate::notice;
use crate::npcs::{NPCS, SECTIONS};
use crate::pages::{self, Act, Entry, Now, Outline, Screen, Tab};
use crate::panel::{Card, Head, Kind, Line, List, Shown, State, Tone, ROWS};
use crate::people;
use crate::search;
use crate::settings::{self, Keep, Switch};
use crate::smooth;
use crate::shelves::Shelf;
use crate::sounds::{self, Sound};
use crate::views::{self, View};
use crate::wardrobe::{Filter, Look, Piece, Wardrobe};
use crate::{catalog, fast, App};

const TITLE: &str = "Leonida Fashion";
/// The longest piece name there is room for as a page title.
const TITLE_MAX: usize = 25;
/// Between two pages in the line above the list.
const PATH: &str = "  \u{203A}  ";
/// How many letters that line has room for, with the count on its right.
const PATH_LETTERS: usize = 62;
/// How often the menu looks at what the player wears.
const LOOK_MS: u64 = 250;
/// How long a row is highlighted before its piece is tried on, and how often that is asked for
/// until it happens.
const REST_MS: u64 = 220;
const TRY_MS: u64 = 100;
/// How often it asks the game whether the character just stands around.
const CALM_MS: u64 = 150;
/// How long the camera stays off after an error.
const CAMERA_REST_MS: u64 = 3_000;
const NOT_SMOOTH: &str = "another mod or this version of the game doesn't let the camera move on every frame, so it moves in small steps";

/// A page that is open.
struct Open {
    id: u32,
    screen: Screen,
    title: String,
    search: String,
    /// The [`Handler::version`] its rows were made for, and whether VIper draws it.
    version: u64,
    plain: bool,
    entries: Vec<Entry>,
    /// The first row on the screen.
    top: usize,
}

/// The highlighted row.
struct Light {
    page: u32,
    row: usize,
    act: Act,
    /// The ways its piece can look, what they differ in, and which one is shown.
    looks: Vec<Look>,
    word: &'static str,
    look: usize,
    since: u64,
}

/// Decides what is tried on.
#[derive(Default)]
struct Fitting {
    /// Not tried until the player looks at something else, and why if it didn't work.
    rest: Option<(Pick, Option<String>)>,
    again: u64,
}

#[derive(Debug, PartialEq, Eq)]
enum Step {
    Wait,
    /// The character shows what they really wear.
    End,
    Try(Pick),
}

impl Fitting {
    /// `want` is highlighted since `since`; `trial` is what the character shows now.
    fn step(&self, now: u64, since: u64, want: Option<Pick>, is_worn: bool, trial: Option<Pick>) -> Step {
        let Some(want) = want else { return Step::End };
        if is_worn || self.rest.as_ref().is_some_and(|r| r.0 == want) {
            return Step::End;
        }
        if trial == Some(want) || now < since + REST_MS || now < self.again {
            return Step::Wait;
        }
        Step::Try(want)
    }

    /// Why a pick can't be tried on.
    fn why(&self, pick: Pick) -> Option<&str> {
        self.rest.as_ref().filter(|r| r.0 == pick)?.1.as_deref()
    }
}

/// What the card says about a pick, and what that depends on.
struct Checked {
    pick: Pick,
    loaded: bool,
    version: u64,
    lessons: usize,
    verdict: Verdict,
}

/// The menu as VIper runs it.
pub struct Handler {
    app: App,
    /// The open pages, the one on the screen last; their ids go up.
    open: Vec<Open>,
    next_id: u32,
    now: Now,
    /// Goes up when the rows of the open pages are out of date.
    version: u64,
    look_at: u64,
    light: Option<Light>,
    /// Where the player was on the first page of each section.
    rows: [usize; 5],
    fitting: Fitting,
    checked: Option<Checked>,
    inputs: Inputs,
    /// What the camera shows, and what the player wants to see instead of the highlighted part.
    view: Option<View>,
    own_view: Option<View>,
    camera_at: u64,
    is_calm: bool,
    calm_at: u64,
    work: Work,
}

/// How long the menu's ticks took, in microseconds: the game waits for them.
#[derive(Default)]
struct Work {
    ticks: u64,
    us: u64,
    longest: u64,
    /// When the menu opened, and how many ticks a second there were before that.
    from: u64,
    before: u64,
}

/// Which row is the first on the screen, so that the highlighted one and its neighbors are there.
fn window(top: usize, selected: usize, count: usize) -> usize {
    top.max((selected + 2).saturating_sub(ROWS)).min(selected.saturating_sub(1)).min(count.saturating_sub(ROWS))
}

/// The title of the page a row leads to.
fn title_of(w: &Wardrobe, screen: &Screen, label: &str) -> String {
    match screen {
        Screen::Place(s) if s.depth == 1 => w.pieces.get(s.from as usize).and_then(|p| p.shelf()).map_or(label, |s| s.title()).to_string(),
        Screen::List(..) if label.starts_with("Everything ") => "Everything".to_string(),
        _ => clip(label, TITLE_MAX),
    }
}

/// How many colors the card has room for.
const MOST_TINTS: usize = 17;

/// The letter of the color each look has, `-` if nobody knows it; "" if they differ in something
/// else or are too many.
fn tints(w: &Wardrobe, looks: &[Look]) -> String {
    let letter = |l: &Look| w.pieces.get(l.0 as usize).and_then(|p| p.tint).map(Tint::letter);
    let is_color = looks.iter().any(|l| l.0 != looks[0].0 && letter(l).is_some());
    if !is_color || looks.len() > MOST_TINTS {
        return String::new();
    }
    looks.iter().map(|l| letter(l).unwrap_or('-')).collect()
}

/// What the left and right keys change on a row that isn't a piece.
fn side_word(act: &Act) -> &'static str {
    match act {
        Act::Tint => "color",
        Act::BodyType => "body",
        Act::GuiseLook(_) => "look",
        Act::Slide(_) => "less, more",
        Act::FaceHeight => "lower, higher",
        _ => "",
    }
}

/// The keys under the list, for the row they work on. `word` is what left and right change on it,
/// `is_on` whether what it shows is worn, and `off` whether there is something to take off.
fn keys(open: &Open, is_first: bool, light: Option<&Entry>, word: &str, is_on: bool, off: bool, camera: bool) -> String {
    let mut first = Vec::from([("\u{2191} \u{2193}", "Browse")]);
    let word = capital(word);
    if !word.is_empty() {
        first.push(("\u{2190} \u{2192}", &word));
    } else if is_first {
        first.push(("\u{2190} \u{2192}", "Section"));
    }
    let enter = light.map_or("", |e| match &e.act {
        Act::Nothing => "",
        Act::Open(_) => "Open",
        Act::Piece(_) | Act::Ink(..) if is_on => "Take off",
        Act::Piece(_) | Act::Style(..) | Act::Outfit(_) | Act::LoadOutfit(..) => "Put it on",
        Act::Ink(..) => "Put them on",
        Act::TakeOff(_) => "Take off",
        Act::Become(_) => "Become",
        Act::Guise(..) => "Take it",
        Act::OwnLook(_) => "Give it back",
        Act::Turn(_) | Act::Layering | Act::ClothesOf | Act::KeepClothes => "Change",
        Act::MenuKey(_) => "Use this key",
        Act::Tint => "Next color",
        Act::BodyType | Act::GuiseLook(_) => "Next",
        Act::Slide(_) | Act::FaceHeight => "Middle",
        _ => "Do it",
    });
    if !enter.is_empty() {
        first.push(("Enter", enter));
    }
    first.push((
        "Backspace",
        if !open.search.is_empty() {
            "Erase"
        } else if is_first {
            "Close"
        } else {
            "Back"
        },
    ));
    let mut second = Vec::new();
    if camera {
        second.push(("Tab", "Next body part"));
    }
    if off {
        second.push(("Delete", "Take off"));
    }
    if open.entries.len() > ROWS {
        second.push(("PgUp PgDn", "Page"));
    }
    let line = |keys: Vec<(&str, &str)>| keys.into_iter().map(|(k, what)| format!("{k}\t{what}")).collect::<Vec<_>>().join("\t");
    [first, second].into_iter().filter(|l| !l.is_empty()).map(line).collect::<Vec<_>>().join("\n")
}

impl Handler {
    pub fn new(app: App) -> Self {
        Handler {
            app,
            open: Vec::new(),
            next_id: 1,
            now: Now::default(),
            version: 0,
            look_at: 0,
            light: None,
            rows: [0; 5],
            fitting: Fitting::default(),
            checked: None,
            inputs: Inputs::default(),
            view: None,
            own_view: None,
            camera_at: 0,
            is_calm: false,
            calm_at: 0,
            work: Work::default(),
        }
    }

    // --- Pages ----------------------------------------------------------------------------------

    /// Makes a page and remembers it as open.
    fn page(&mut self, screen: Screen, title: &str) -> Page {
        let id = self.next_id;
        self.next_id += 1;
        let entries = pages::entries(&self.app.wardrobe(), &self.now, &screen, "");
        self.open.push(Open {
            id,
            screen,
            title: title.to_string(),
            search: String::new(),
            version: self.version,
            plain: self.now.plain,
            entries,
            top: 0,
        });
        self.made(self.open.len() - 1)
    }

    /// An open page as VIper wants it.
    fn made(&self, at: usize) -> Page {
        let o = &self.open[at];
        // VIper's menu shows the mod's name above the first page.
        let title = if at == 0 && o.screen == Screen::Tab(Tab::Wardrobe) { TITLE } else { &o.title };
        let mut page = Page::new(o.id, title, o.entries.iter().map(Entry::row).collect());
        if pages::hint(&o.screen).is_some() {
            page.search = Some(o.search.clone());
        }
        if o.plain {
            page
        } else {
            page.drawn_by_mod()
        }
    }

    /// Goes to the first page of a section.
    fn show_tab(&mut self, menu: &mut Menu, tab: Tab) {
        let Some(page) = menu.page_mut() else { return };
        self.open.clear();
        *page = self.page(Screen::Tab(tab), tab.name());
        page.select(self.rows[tab as usize]);
    }

    /// Looks at what the rows depend on.
    fn look(&mut self, g: &Game<'_>) {
        self.look_at = g.now_ms() + LOOK_MS;
        let app = &self.app;
        let (dresser, people, keeper) = (app.dresser(), app.people(), app.keeper());
        let (model, kept) = (people::model_now(g), keeper.kept());
        let lead = people.lead(g, kept);
        let person = self.open.last().and_then(|o| if let Screen::Person(who) = o.screen { Some(who) } else { None });
        let now = Now {
            worn: dresser.worn(g),
            female: dress::is_female(g),
            settings: app.settings(),
            changed: dresser.has_changed(g),
            saving: app.saving(),
            here: people.here(g),
            model,
            coming: people.coming(),
            lead,
            is_kept: lead.is_some_and(|l| kept[l].is_some() && kept[l] == model),
            outfits: people.outfits(g),
            remembers: !keeper.is_empty() || lead.is_some_and(|l| app.guise().is_worn(l)),
            adds: dresser.is_adding(),
            plain: app.panel().is_broken(),
            recent: keeper.recent(),
            saved: Vec::new(),
            body: Some(app.body().seen(g)),
            key: app.key(),
            guise: app.guise().seen(lead, person),
        };
        let w = app.wardrobe();
        let outline = |o: &Saved| Outline {
            n: o.n,
            title: o.title(),
            is_named: o.name.is_some(),
            pieces: o.items.len(),
            is_on: w.is_look_on(&now.worn.items, &o.items, false),
        };
        let saved = model.map_or_else(Vec::new, |m| keeper.outfits().of(m).iter().map(outline).collect());
        let now = Now { saved, ..now };
        if now != self.now {
            self.now = now;
            self.version += 1;
        }
    }

    /// Forgets the pages the player left: the menu closes them by itself.
    fn forget_left(&mut self, page: u32) {
        let before = self.open.len();
        self.open.retain(|o| o.id <= page);
        if self.open.len() < before {
            self.sound(Sound::Back);
        }
    }

    fn sound(&self, sound: Sound) {
        if self.app.settings().sounds {
            sounds::play(sound);
        }
    }

    /// What the highlighted row sounds like when it is chosen.
    fn sound_of(&self, act: &Act) -> Option<Sound> {
        let w = self.app.wardrobe();
        Some(match act {
            Act::Nothing => return None,
            Act::Open(_) | Act::Retry => Sound::Enter,
            Act::Piece(_) | Act::Ink(..) if self.pick(&w).is_some_and(|p| self.is_worn(&w, p)) => Sound::Off,
            Act::TakeOff(_) | Act::DropOutfit(_) | Act::PutBack | Act::Forget | Act::OwnLook(_) | Act::OwnBody | Act::Slide(_) => Sound::Off,
            Act::Turn(_) | Act::Tint | Act::ClothesOf | Act::Layering | Act::KeepClothes | Act::BodyType | Act::GuiseLook(_) => Sound::Turn,
            _ => Sound::On,
        })
    }

    /// Makes the rows of the page on the screen again if they are out of date.
    fn refresh(&mut self, menu: &mut Menu) {
        let (Some(page), Some(open)) = (menu.page_mut(), self.open.last_mut()) else { return };
        if open.id != page.id || open.version == self.version {
            return;
        }
        open.entries = pages::entries(&self.app.wardrobe(), &self.now, &open.screen, &open.search);
        open.version = self.version;
        if open.plain == self.now.plain {
            page.set_rows(open.entries.iter().map(Entry::row).collect::<Vec<Row>>());
            return;
        }
        // The mod's own screen is gone: from now on VIper draws the page.
        open.plain = self.now.plain;
        let row = page.selected();
        *page = self.made(self.open.len() - 1);
        page.select(row);
    }

    // --- The highlighted row --------------------------------------------------------------------

    fn entry(&self) -> Option<&Entry> {
        let (open, light) = (self.open.last()?, self.light.as_ref()?);
        open.entries.get(light.row)
    }

    /// Follows the highlighted row.
    fn follow(&mut self, g: &Game<'_>, menu: &Menu) {
        let (Some(page), Some(open)) = (menu.page(), self.open.last_mut()) else { return };
        let row = page.selected();
        let Some(e) = open.entries.get(row) else {
            self.light = None;
            return;
        };
        open.top = window(open.top, row, open.entries.len());
        if let (Screen::Tab(tab), true) = (open.screen, open.search.is_empty()) {
            self.rows[tab as usize] = row;
        }
        let before = self.light.as_ref();
        if before.is_some_and(|l| l.page == page.id && l.row == row && l.act == e.act) {
            return;
        }
        let is_new = before.is_none_or(|l| l.page != page.id);
        let has_moved = before.is_some_and(|l| l.page == page.id && l.row != row);
        if is_new {
            self.own_view = None;
        }
        let w = self.app.wardrobe();
        let (looks, word) = match e.act {
            Act::Piece(i) => (w.looks(i, self.now.limit()), pages::looks_of(&w, i, self.now.limit()).0),
            Act::Style(i, style) => (Vec::from([(i, style)]), ""),
            _ => (Vec::new(), side_word(&e.act)),
        };
        let look = e.piece().map_or(0, |i| {
            // What is worn is shown as it is worn, unless something else was asked for.
            let filter = match open.screen {
                Screen::List(_, filter) => filter,
                Screen::Brand(b) => Filter::of_brand(b),
                _ => Filter::NONE,
            };
            let words = search::words(&open.search);
            let style = |l: &Look| w.pieces.get(l.0 as usize).and_then(|p| self.now.worn_in(p.hash));
            let is_worn = |l: &Look| style(l).is_some() && w.answers_like(l.0, i, &words, filter);
            let exact = looks.iter().position(|l| is_worn(l) && style(l) == Some(l.1));
            exact.or_else(|| looks.iter().position(is_worn)).or_else(|| looks.iter().position(|l| l.0 == i)).unwrap_or(0)
        });
        self.light = Some(Light { page: page.id, row, act: e.act.clone(), looks, word, look, since: g.now_ms() });
        self.fitting.rest = None;
        if has_moved {
            self.sound(Sound::Tick);
        }
    }

    /// The piece the highlighted row shows: one color of it in one style.
    fn piece<'w>(&self, w: &'w Wardrobe) -> Option<(&'w Piece, Look)> {
        let light = self.light.as_ref()?;
        let look = *light.looks.get(light.look)?;
        Some((w.pieces.get(look.0 as usize)?, look))
    }

    /// What is worn of the piece in the highlighted row, whichever color that is.
    fn worn_here(&self, w: &Wardrobe) -> Vec<u32> {
        let Some((_, (i, _))) = self.piece(w) else { return Vec::new() };
        w.pieces[w.colors(i)].iter().map(|p| p.hash).filter(|h| self.now.worn_in(*h).is_some()).collect()
    }

    /// What the highlighted row puts on.
    fn pick(&self, w: &Wardrobe) -> Option<Pick> {
        if let Some((p, (_, variant))) = self.piece(w) {
            return Some(Pick::Piece(Item { hash: p.hash, variant }));
        }
        match self.light.as_ref()?.act {
            Act::Outfit(i) => Some(Pick::Outfit(i)),
            Act::Ink(who, look) => Some(Pick::Ink(who, look)),
            Act::LoadOutfit(n, part) => Some(Pick::Saved(n, part)),
            Act::Open(Screen::SavedOne(n) | Screen::Rename(n)) | Act::NameOutfit(n) | Act::DropOutfit(n) => Some(Pick::Saved(n, Part::All)),
            _ => None,
        }
    }

    /// An outfit saved for the character the player is.
    fn saved(&self, n: u32) -> Option<Saved> {
        self.app.keeper().outfits().find(self.now.model?, n)
    }

    /// The tattoos of one look of somebody.
    fn ink<'w>(&self, w: &'w Wardrobe, who: u16, look: u16) -> &'w [u32] {
        w.inked(who).and_then(|p| p.looks.get(usize::from(look))).map_or(&[], |l| l)
    }

    fn is_worn(&self, w: &Wardrobe, pick: Pick) -> bool {
        let on = &self.now.worn.items;
        match pick {
            Pick::Piece(i) => on.contains(&i),
            Pick::Outfit(i) => w.outfits.get(i as usize).is_some_and(|o| !o.items.is_empty() && o.items.iter().all(|i| on.contains(i))),
            Pick::Ink(who, look) => self.ink(w, who, look).iter().all(|h| on.iter().any(|i| i.hash == *h)),
            Pick::Saved(n, part) => self.saved(n).is_some_and(|o| w.is_look_on(on, &o.items, part == Part::Clothes)),
        }
    }

    /// The next look of the highlighted piece, or the one before.
    fn turn_look(&mut self, g: &Game<'_>, right: bool) {
        let Some(light) = &mut self.light else { return };
        let n = light.looks.len();
        if n > 1 {
            light.look = (light.look + if right { 1 } else { n - 1 }) % n;
            light.since = g.now_ms();
            self.fitting.rest = None;
            self.sound(Sound::Turn);
        }
    }

    /// Shows the list on the screen in the next color, or the one before.
    fn turn_tint(&mut self, right: bool) {
        let w = self.app.wardrobe();
        let limit = self.now.limit();
        let Some(open) = self.open.last_mut() else { return };
        let Screen::List(spot, filter) = open.screen else { return };
        let all: Vec<Option<Tint>> = [None].into_iter().chain(w.tints(spot, filter.brand, limit).into_iter().map(Some)).collect();
        open.screen = Screen::List(spot, Filter { tint: settings::turn(&all, filter.tint, right), ..filter });
        open.top = 0;
        self.version += 1;
    }

    // --- What a row does ------------------------------------------------------------------------

    fn act(&mut self, g: &Game<'_>, menu: &mut Menu, act: Act) -> Answer {
        let w = self.app.wardrobe();
        let (dresser, people, keeper) = (self.app.dresser(), self.app.people(), self.app.keeper());
        let mode = self.now.settings.layering;
        match act {
            Act::Nothing => {}
            Act::Open(screen) => {
                let label = self.entry().map(|e| e.label.clone()).unwrap_or_default();
                if let Screen::Person(who) = screen {
                    self.now.guise = self.app.guise().seen(self.now.lead, Some(who));
                }
                let mut page = self.page(pages::target(&w, &self.now, screen), &title_of(&w, &screen, &label));
                // The clothes come first; the color is one row up.
                if self.open.last().and_then(|o| o.entries.first()).is_some_and(|e| e.act == Act::Tint) {
                    page.select(1);
                }
                menu.push(page);
            }
            Act::Piece(i) => {
                let (Some((p, _)), Some(pick)) = (self.piece(&w), self.pick(&w)) else { return Ok(()) };
                let has_looks = self.light.as_ref().is_some_and(|l| l.looks.len() > 1);
                if self.now.plain && has_looks && !self.worn_here(&w).is_empty() {
                    let page = self.page(Screen::Styles(i), &clip(&p.label, TITLE_MAX));
                    menu.push(page);
                    return Ok(());
                }
                if self.is_worn(&w, pick) {
                    return self.take_off(g, &[p.hash]);
                }
                dresser.wear(g, pick, mode)?;
            }
            Act::Style(i, variant) => {
                let Some(p) = w.pieces.get(i as usize) else { return Ok(()) };
                dresser.wear(g, Pick::Piece(Item { hash: p.hash, variant }), mode)?;
            }
            Act::TakeOff(hashes) => return self.take_off(g, &hashes),
            Act::Outfit(i) => dresser.wear(g, Pick::Outfit(i), mode)?,
            Act::Ink(who, look) => {
                let w = self.app.wardrobe();
                if self.is_worn(&w, Pick::Ink(who, look)) {
                    return self.take_off(g, self.ink(&w, who, look));
                }
                dresser.wear(g, Pick::Ink(who, look), mode)?;
            }
            Act::Become(i) => {
                let (model, kept) = (people::model_of(i), keeper.kept());
                let lead = people::lead_of(model);
                if self.now.model == Some(model) {
                    if self.now.outfits.0 > 1 {
                        people.next_outfit(g, &dresser)?;
                    }
                } else if lead.is_some() && lead == people.lead(g, kept) {
                    keeper.yourself(g, &people, &dresser)?;
                } else {
                    people.turn_into(g, &dresser, model, kept, self.now.settings.carry_clothes)?;
                }
            }
            Act::Guise(who, what) => self.app.guise().borrow(g, &w, &dresser, who, what, self.now.settings.carry_clothes)?,
            Act::GuiseLook(who) => self.app.guise().turn(who, true),
            Act::OwnLook(what) => self.app.guise().give_back(g, &w, &dresser, what)?,
            Act::Yourself => keeper.yourself(g, &people, &dresser)?,
            Act::NextOutfit => people.next_outfit(g, &dresser)?,
            Act::Turn(which) => {
                let on = !self.now.settings.is_on(which);
                self.app.change_settings(g, |s| s.set(which, on))?;
                match which {
                    Switch::SmoothCamera if !on => smooth::remove(),
                    Switch::SmoothCamera if !self.app.smooth_camera(g) => return Err(NOT_SMOOTH.to_string()),
                    Switch::KeepCharacter => keeper.set_keeping(g, on, &people),
                    Switch::SmoothCamera | Switch::LivePreview | Switch::Camera | Switch::CarryClothes | Switch::OnlyMyFit | Switch::ShowTeeth | Switch::Sounds => {}
                }
            }
            Act::Tint => self.turn_tint(true),
            Act::ClothesOf => self.app.change_settings(g, |s| s.clothes_of = settings::turn(&settings::CLOTHES_OF, s.clothes_of, true))?,
            Act::Layering => self.app.change_settings(g, |s| s.layering = settings::turn(&Mode::ALL, s.layering, true))?,
            Act::MenuKey(key) => {
                hotkey::choose(g, key)?;
                self.app.set_key(key);
                self.look(g);
                self.version += 1;
                dress::tell(g, &format!("{key} opens this menu now"));
            }
            Act::KeepClothes => self.app.change_settings(g, |s| s.keep_clothes = settings::turn(&Keep::ALL, s.keep_clothes, true))?,
            Act::KeepNow => {
                dresser.end_trial(g);
                if !dresser.adopt(g) {
                    return Err("your clothes are just changing; try again".to_string());
                }
                let when = if self.now.settings.keep_clothes == Keep::Off {
                    ". Turn on Bring my clothes back to get them back after loading"
                } else {
                    ""
                };
                dress::tell(g, &format!("these clothes are remembered now{when}"));
            }
            Act::SaveOutfit(n) => {
                dresser.end_trial(g);
                let model = self.now.model.ok_or("your character can't be told")?;
                let items = dresser.worn(g).items;
                if items.is_empty() {
                    return Err("your clothes are just changing; try again".to_string());
                }
                let title = keeper.save_outfit(g, model, n, items).map_err(dress::reason)?;
                dress::tell(g, &format!("saved as {title}"));
                self.look(g);
                self.version += 1;
            }
            Act::Own => {
                dresser.end_trial(g);
                let worn: Vec<u32> = dresser.worn(g).items.iter().map(|i| i.hash).collect();
                self.app.closet().put(g, &w, &worn)?;
            }
            Act::LoadOutfit(n, part) => dresser.wear(g, Pick::Saved(n, part), mode)?,
            Act::NameOutfit(n) => {
                let model = self.now.model.ok_or("your character can't be told")?;
                let typed = self.open.last().map(|o| o.search.clone()).unwrap_or_default();
                let title = keeper.name_outfit(g, model, n, &typed).map_err(dress::reason)?.ok_or("this outfit was deleted")?;
                self.back(menu);
                // The page of the outfit goes by its name.
                if let (Some(open), Some(page)) = (self.open.last_mut(), menu.page_mut()) {
                    open.title = clip(&title, TITLE_MAX);
                    page.title = open.title.clone();
                }
                self.look(g);
                self.version += 1;
            }
            Act::DropOutfit(n) => {
                let model = self.now.model.ok_or("your character can't be told")?;
                keeper.delete_outfit(g, model, n).map_err(dress::reason)?;
                self.back(menu);
                self.look(g);
                self.version += 1;
            }
            Act::Repair => dresser.repair(g)?,
            Act::PutBack => {
                let (guise, lead) = (self.app.guise(), self.now.model.and_then(people::lead_of));
                // Somebody else's face may have been on already then.
                dresser.put_back(g, |items| lead.map_or_else(|| items.clone(), |l| guise.own(l, &items)))?;
                guise.forget(g);
            }
            Act::Forget => {
                keeper.forget(g)?;
                self.app.guise().forget(g);
                dress::tell(g, "nothing is kept any more");
            }
            Act::BodyType => self.app.body().next_type(g, true),
            Act::Slide(i) => self.app.body().clear(g, i),
            Act::FaceHeight => self.app.guise().raise(g, None),
            Act::OwnBody => self.app.body().reset(g),
            Act::Grab => {
                if self.app.saving().is_none() {
                    self.app.read(g)?;
                    self.app.save_files(g, true);
                    self.version += 1;
                }
            }
            Act::Retry => {
                let read = self.app.read(g);
                self.look(g);
                self.version += 1;
                match read {
                    Ok(()) => self.show_tab(menu, Tab::Wardrobe),
                    Err(why) => {
                        if let Some(o) = self.open.last_mut() {
                            o.screen = Screen::Failed(why);
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// Back to the page before this one.
    fn back(&mut self, menu: &mut Menu) {
        menu.input(Input::Back);
        if let Some(page) = menu.page().map(|p| p.id) {
            self.forget_left(page);
        }
    }

    /// Takes pieces off. The highlighted one isn't tried on again right away.
    fn take_off(&mut self, g: &Game<'_>, hashes: &[u32]) -> Answer {
        if hashes.is_empty() {
            return Ok(());
        }
        self.app.dresser().take_off(g, hashes)?;
        self.fitting.rest = self.pick(&self.app.wardrobe()).map(|p| (p, None));
        Ok(())
    }

    /// What the Delete key takes off: the highlighted piece, or what is worn of a category.
    fn to_take_off(&self, w: &Wardrobe) -> Vec<u32> {
        let of = |spot, brand| w.worn_of(spot, brand, &self.now.worn.items).iter().map(|x| x.1.hash).collect();
        match self.light.as_ref().map(|l| &l.act) {
            Some(Act::TakeOff(hashes)) => hashes.clone(),
            Some(Act::Open(Screen::Place(spot))) => of(*spot, None),
            Some(Act::Open(Screen::List(spot, filter))) => of(*spot, filter.brand),
            Some(Act::Open(Screen::Brand(b))) => of(w.all(), Some(*b)),
            Some(Act::Ink(who, look)) => self.ink(w, *who, *look).to_vec(),
            Some(Act::Open(Screen::InkOf(who))) => {
                let all = w.inked(*who).map_or(&[][..], |p| &p.all);
                all.iter().copied().filter(|h| self.now.worn_in(*h).is_some()).collect()
            }
            _ => self.worn_here(w),
        }
    }

    // --- While it is open -----------------------------------------------------------------------

    /// Shows the highlighted piece on the character.
    fn try_on(&mut self, g: &Game<'_>, w: &Wardrobe, is_calm: bool) {
        let dresser = self.app.dresser();
        let want = self.pick(w);
        #[cfg(feature = "watch")]
        let want = self.app.lab().pick.get().or(want);
        let want = want.filter(|_| is_calm && self.now.settings.live_preview && self.now.coming.is_none());
        let since = self.light.as_ref().map_or(0, |l| l.since);
        let now = g.now_ms();
        let is_worn = want.is_some_and(|p| self.is_worn(w, p));
        match self.fitting.step(now, since, want, is_worn, dresser.trial().map(|t| t.0)) {
            Step::Wait => {}
            Step::End => dresser.end_trial(g),
            Step::Try(pick) => {
                self.fitting.again = now + TRY_MS;
                if let Err(why) = dresser.try_on(g, pick, self.now.settings.layering) {
                    viper::log!("can't try it on: {why}");
                    self.fitting.rest = Some((pick, Some(why)));
                    dresser.end_trial(g);
                }
            }
        }
    }

    /// Moves the camera to what is highlighted.
    fn film(&mut self, g: &Game<'_>, moves: Moves, is_calm: bool) {
        let app = self.app.clone();
        let mut studio = app.studio();
        if !self.now.settings.camera || !is_calm || g.now_ms() < self.camera_at {
            self.view = None;
            if studio.is_on() {
                studio.stop(g);
            }
            return;
        }
        let part = self.entry().map(|e| e.view).or_else(|| self.open.last().map(|o| pages::view_of_page(&o.screen)));
        #[cfg(feature = "watch")]
        let part = app.lab().view.get().or(part);
        if moves.next || moves.previous {
            self.own_view = Some(views::next(self.view.map_or("", |v| v.name), moves.previous));
        }
        if let Some(view) = self.own_view.or(part).filter(|v| self.view != Some(*v)) {
            // A mouth is too small a thing for a height that fits everybody.
            let height = if view.name == views::MOUTH.name { fast::mouth().unwrap_or(view.height) } else { view.height };
            studio.look(View { height, ..view });
            self.view = Some(view);
        }
        if moves.flip {
            studio.flip();
        }
        if let Err(e) = studio.tick(g, moves) {
            viper::log!("camera: {e}");
            self.camera_at = g.now_ms() + CAMERA_REST_MS;
        }
    }

    /// What the card says about the highlighted piece.
    fn verdict(&mut self, g: &Game<'_>, w: &Wardrobe, pick: Pick, loaded: bool) -> Verdict {
        let lessons = self.app.dresser().lessons();
        let is_same = |c: &&Checked| c.pick == pick && c.loaded == loaded && c.version == self.version && c.lessons == lessons;
        if let Some(c) = self.checked.as_ref().filter(is_same) {
            return c.verdict.clone();
        }
        let verdict = match pick {
            Pick::Outfit(_) => fit::of_outfit(),
            Pick::Ink(..) => fit::of_tattoos(),
            Pick::Saved(_, part) => fit::of_saved(part),
            Pick::Piece(i) => {
                let outlook = self.app.dresser().outlook(g, i, self.now.settings.layering);
                match (outlook, w.find(i.hash)) {
                    (Some((worn, change)), Some(p)) => {
                        fit::of_piece(w, &worn, &change, p, i.variant, |i| catalog::shape(i.hash, i.variant))
                    }
                    _ => Verdict::default(),
                }
            }
        };
        self.checked = Some(Checked { pick, loaded, version: self.version, lessons, verdict: verdict.clone() });
        verdict
    }

    fn card(&mut self, g: &Game<'_>, w: &Wardrobe) -> Card {
        let Some(act) = self.light.as_ref().map(|l| l.act.clone()) else { return Card::default() };
        let who = match &act {
            Act::Become(i) | Act::Open(Screen::Person(i)) | Act::Guise(i, _) | Act::GuiseLook(i) => Some(*i),
            _ => None,
        };
        if let Some(i) = who {
            let (_, raw, section, label) = NPCS[usize::from(i)];
            let model = Some(people::model_of(i));
            let is_look = matches!(act, Act::Guise(..) | Act::GuiseLook(_));
            let (state, fit) = match (self.now.coming == model, self.now.model == model) {
                (true, _) => (State::Loading, "Just a moment."),
                (_, true) => (State::Nothing, "This is you now."),
                _ if self.now.guise.coming.is_some_and(|c| c.0 == i) => (State::Loading, "Just a moment."),
                _ if is_look => (State::Nothing, "It stays on after loading, until you give it back."),
                _ if matches!(act, Act::Open(_)) => (State::Nothing, "Take their face, their body or their whole look, or play as them."),
                _ if people::is_animal(i) => (State::Nothing, "Animals can't wear clothes, drive or shoot."),
                _ if self.now.settings.keep_character => {
                    (State::Nothing, "You stay this character, also after loading, until you go back.")
                }
                _ => (State::Nothing, "You are this character until the game loads again."),
            };
            return Card {
                title: label.to_string(),
                place: SECTIONS[usize::from(section)].0.to_string(),
                icon: icons::of_section(section),
                style: raw.to_string(),
                fit: fit.to_string(),
                state,
                ..Card::default()
            };
        }
        let Some(pick) = self.pick(w) else { return Card::default() };
        let mut card = match (self.piece(w), pick) {
            (Some((p, look)), _) => Card {
                title: p.label.clone(),
                place: if p.place.is_some() { p.path() } else { "Skin tone".to_string() },
                icon: if p.place.is_some() { p.icon() } else { Icon::Art("palette", 5) },
                tints: self.light.as_ref().map_or_else(String::new, |l| tints(w, &l.looks)),
                style: w.look_name(look),
                at: self.light.as_ref().map_or(0, |l| l.look) + 1,
                of: self.light.as_ref().map_or(0, |l| l.looks.len()),
                ..Card::default()
            },
            (None, Pick::Outfit(i)) => {
                let Some(o) = w.outfits.get(i as usize) else { return Card::default() };
                Card {
                    title: o.label.clone(),
                    place: "Complete outfits".to_string(),
                    icon: Icon::Art("hanger", 1),
                    style: format!("{} pieces", o.items.len()),
                    ..Card::default()
                }
            }
            (None, Pick::Saved(n, _)) => {
                let Some(o) = self.saved(n) else { return Card::default() };
                Card {
                    title: o.title(),
                    place: "My outfits".to_string(),
                    icon: Icon::Art("hanger", 1),
                    style: format!("{} pieces", o.items.len()),
                    ..Card::default()
                }
            }
            (None, Pick::Ink(who, look)) => Card {
                title: format!("{}'s tattoos", NPCS[usize::from(who)].3),
                place: "Tattoos".to_string(),
                icon: icons::of_shelf(Shelf::Tattoos),
                style: match self.ink(w, who, look).len() {
                    1 => "1 tattoo".to_string(),
                    n => format!("{n} tattoos"),
                },
                ..Card::default()
            },
            _ => return Card::default(),
        };
        let phase = self.app.dresser().trial().filter(|t| t.0 == pick).map(|t| t.1);
        let is_loading = matches!(pick, Pick::Piece(i) if self.now.worn.loading.contains(&i));
        let refused = self.fitting.why(pick).map(sentence);
        let (state, why) = match phase {
            _ if is_loading => (State::Loading, None),
            _ if self.is_worn(w, pick) => (State::Wearing, None),
            Some(Phase::Misfit(why)) => (State::Misfit, Some(sentence(&why))),
            Some(Phase::Loading) => (State::Loading, None),
            Some(Phase::On) => (State::Preview, None),
            None => (State::Nothing, refused),
        };
        card.state = state;
        if let Some(why) = why {
            (card.fit, card.tone) = (why, Tone::Warning);
        } else if state != State::Wearing {
            let v = self.verdict(g, w, pick, state == State::Preview);
            (card.fit, card.tone) = (v.text, v.tone);
        }
        card
    }

    /// Everything the mod's own screen shows.
    fn shown(&mut self, g: &Game<'_>, w: &Wardrobe) -> Shown {
        let card = self.card(g, w);
        let film = self.view.filter(|_| self.app.studio().is_on());
        let (Some(open), Some(first)) = (self.open.last(), self.open.first()) else { return Shown::default() };
        let row = self.light.as_ref().map_or(0, |l| l.row);
        let word = self.light.as_ref().map_or("", |l| l.word);
        let is_on = self.pick(w).is_some_and(|p| self.is_worn(w, p));
        let line = |(i, e): (usize, &Entry)| {
            // A brand writes its name its own way.
            let label = if let Act::Open(Screen::Brand(_)) = e.act { e.icon.key() } else { e.label.clone() };
            let mut l = Line { kind: e.kind, icon: e.icon, label, detail: e.detail.clone(), mark: e.mark };
            if i == row && card.of > 1 {
                l.kind = Kind::Choice;
                if !is_on {
                    l.detail = format!("{word} {} of {}", card.at, card.of);
                }
            }
            l
        };
        let light = open.entries.get(row);
        // The text goes with the color that is shown.
        let about = match (light.map(|e| &e.act), self.piece(w)) {
            (Some(Act::Piece(_)), Some((p, _))) if p.place.is_some() => pages::about(&self.now, p, ""),
            _ => light.map(|e| e.about.clone()).unwrap_or_default(),
        };
        let titles: Vec<&str> = self.open.iter().map(|o| o.title.as_str()).collect();
        let count = format!("{} / {}", crate::names::count(row + 1), crate::names::count(open.entries.len()));
        let how = "Numpad 7/9 or right stick turns, Home/End zooms.\nTab shows the next part, Insert the other side.";
        Shown {
            head: Head {
                tab: match first.screen {
                    Screen::Tab(tab) => tab as u32,
                    _ => 0,
                },
                path: path(&titles, PATH_LETTERS.saturating_sub(count.len())),
                count,
                search: open.search.clone(),
                hint: pages::hint(&open.screen).unwrap_or("").to_string(),
            },
            list: List {
                lines: open.entries.iter().enumerate().skip(open.top).take(ROWS).map(line).collect(),
                selected: row.saturating_sub(open.top),
                top: open.top,
                count: open.entries.len(),
                page: open.id,
            },
            about: notice::text(g.now_ms()).map_or(about, |said| clip(&said, pages::TEXT_MAX)),
            keys: keys(open, self.open.len() == 1, light, word, is_on, !self.worn_here(w).is_empty(), film.is_some()),
            card,
            view: film.map_or("", |v| v.name).to_string(),
            how: how.to_string(),
            key: self.now.key.clone(),
        }
    }

    /// Puts everything away that only the open menu needs.
    fn leave(&mut self, g: &Game<'_>) {
        notice::set_up(false);
        if !self.open.is_empty() {
            self.sound(Sound::Close);
        }
        self.open.clear();
        self.light = None;
        self.view = None;
        self.own_view = None;
        self.checked = None;
        self.app.dresser().end_trial(g);
        self.app.mouth().close(g);
        let mut studio = self.app.studio();
        if studio.is_on() {
            studio.stop(g);
        }
        drop(studio);
        self.app.close_camera(g);
        self.app.panel().hide(g);
        if let Some(pictures) = smooth::report() {
            viper::log!("camera: {pictures}");
        }
        let work = core::mem::take(&mut self.work);
        let parts: Vec<String> = g.take_profile().iter().map(|s| format!("{} {}x{}/{}", s.name, s.count, s.mean_us(), s.max_us)).collect();
        if let Some(mean) = work.us.checked_div(work.ticks) {
            let pace = work.ticks * 1000 / g.now_ms().saturating_sub(work.from).max(1);
            viper::log!(
                "the menu took {mean} us of each of {} ticks, at most {}; {pace} ticks a second, {} before it: {}",
                work.ticks,
                work.longest,
                work.before,
                parts.join(", ")
            );
        }
    }
}

impl MenuHandler for Handler {
    fn open(&mut self, g: &Game<'_>) -> Result<Page> {
        self.open.clear();
        self.light = None;
        self.inputs.reset();
        (self.camera_at, self.calm_at) = (0, 0);
        self.work = Work { from: g.now_ms(), before: self.app.pace(), ..Work::default() };
        self.version += 1;
        self.app.panel().load(g);
        self.app.open_camera(g);
        let read = if self.app.wardrobe().is_empty() { self.app.read(g) } else { Ok(()) };
        self.look(g);
        let screen = read.map_or_else(Screen::Failed, |()| Screen::Tab(Tab::Wardrobe));
        let mut page = self.page(screen, Tab::Wardrobe.name());
        page.select(self.rows[Tab::Wardrobe as usize]);
        self.sound(Sound::Open);
        Ok(page)
    }

    fn event(&mut self, g: &Game<'_>, menu: &mut Menu, event: Event) -> Result<()> {
        match event {
            Event::Selected { page, row } | Event::Toggled { page, row, .. } => {
                self.forget_left(page);
                self.follow(g, menu);
                let act = self.open.last().filter(|o| o.id == page).and_then(|o| o.entries.get(row)).map(|e| e.act.clone());
                let act = act.unwrap_or(Act::Nothing);
                let mut sound = self.sound_of(&act);
                if let Err(why) = self.act(g, menu, act) {
                    dress::tell(g, &why);
                    sound = Some(Sound::No);
                }
                if let Some(sound) = sound {
                    self.sound(sound);
                }
                self.look(g);
                // A switch turns by itself, even if that didn't work.
                self.version += 1;
            }
            Event::Search { page, text } => {
                self.forget_left(page);
                if let Some(o) = self.open.last_mut() {
                    o.search = text;
                    o.top = 0;
                }
                self.version += 1;
            }
            Event::Moved { page, .. } if self.inputs.steering() || self.inputs.typing() => {
                if let (Some(p), Some(light)) = (menu.page_mut(), self.light.as_ref().filter(|l| l.page == page)) {
                    p.select(light.row);
                }
            }
            Event::Side { page, right } if !self.inputs.steering() && !self.inputs.typing() => {
                self.forget_left(page);
                self.follow(g, menu);
                match (self.light.as_ref(), self.open.last().map(|o| o.screen)) {
                    (Some(l), _) if l.act == Act::Tint => {
                        self.turn_tint(right);
                        self.sound(Sound::Turn);
                    }
                    (Some(l), _) if matches!(l.act, Act::Slide(_) | Act::BodyType) => {
                        let body = self.app.body();
                        match l.act {
                            Act::Slide(i) => body.turn(g, i, right),
                            _ => body.next_type(g, right),
                        }
                        self.sound(Sound::Tick);
                        self.look(g);
                    }
                    (Some(l), _) if l.act == Act::FaceHeight => {
                        self.app.guise().raise(g, Some(right));
                        self.sound(Sound::Tick);
                        self.look(g);
                    }
                    (Some(l), _) if matches!(l.act, Act::GuiseLook(_)) => {
                        if let Act::GuiseLook(who) = l.act {
                            self.app.guise().turn(who, right);
                        }
                        self.sound(Sound::Turn);
                        self.look(g);
                    }
                    (Some(l), _) if l.looks.len() > 1 => self.turn_look(g, right),
                    (_, Some(Screen::Tab(tab))) => {
                        self.show_tab(menu, settings::turn(&Tab::ALL, tab, right));
                        self.sound(Sound::Tab);
                    }
                    _ => {}
                }
            }
            Event::Closed => self.leave(g),
            _ => {}
        }
        self.refresh(menu);
        Ok(())
    }

    fn tick(&mut self, g: &Game<'_>, menu: &mut Menu) {
        let start = sys::now_us();
        self.all(g, menu);
        let us = sys::now_us() - start;
        let work = &mut self.work;
        (work.ticks, work.us, work.longest) = (work.ticks + 1, work.us + us, work.longest.max(us));
    }

    fn closed(&mut self, g: &Game<'_>) {
        self.leave(g);
    }
}

impl Handler {
    /// Does what the lab chose.
    #[cfg(feature = "watch")]
    fn asked(&mut self, g: &Game<'_>, menu: &mut Menu) {
        for act in self.app.lab().ask.take() {
            let answer = if act == Act::Nothing {
                self.show_tab(menu, Tab::Wardrobe);
                Ok(())
            } else {
                self.act(g, menu, act.clone())
            };
            viper::log!("LAB chose {act:?}: {answer:?}");
            self.look(g);
            self.version += 1;
            self.refresh(menu);
            self.follow(g, menu);
        }
    }

    /// Everything a tick does.
    fn all(&mut self, g: &Game<'_>, menu: &mut Menu) {
        let Some(page) = menu.page().map(|p| p.id) else { return };
        notice::set_up(!self.now.plain);
        self.forget_left(page);
        let now = g.now_ms();
        if now >= self.look_at {
            g.time("look", || self.look(g));
        }
        g.time("rows", || {
            self.refresh(menu);
            self.follow(g, menu);
        });
        #[cfg(feature = "watch")]
        self.asked(g, menu);
        let w = self.app.wardrobe();
        let moves = g.time("keys", || self.inputs.read(g));
        if moves.take_off {
            if let Err(why) = self.take_off(g, &self.to_take_off(&w)) {
                dress::tell(g, &why);
            }
            self.look(g);
        }
        if now >= self.calm_at {
            self.is_calm = g.time("calm", || dress::is_calm(g));
            self.calm_at = now + CALM_MS;
        }
        let is_calm = self.is_calm;
        g.time("try on", || self.try_on(g, &w, is_calm));
        g.time("camera", || self.film(g, moves, is_calm));
        let is_at_grills = is_calm
            && self.app.settings().show_teeth
            && self.now.coming.is_none()
            && self.entry().is_some_and(|e| e.view.name == views::MOUTH.name);
        g.time("mouth", || self.app.mouth().tick(g, is_at_grills));
        if !self.now.plain {
            let shown = g.time("text", || self.shown(g, &w));
            g.time("screen", || self.app.panel().draw(g, &shown));
        }
    }
}

/// The open pages from the first one down. The first ones go if there is no room for all: where the
/// player is says more than where they came from.
fn path(titles: &[&str], letters: usize) -> String {
    let fits = |from: &usize| titles[*from..].join(PATH).chars().count() <= letters;
    let last = titles.len().saturating_sub(1);
    titles[(0..last).find(fits).unwrap_or(last)..].join(PATH)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wardrobe::tests::from_index;
    use crate::wardrobe::Limit;

    const A: Pick = Pick::Piece(Item { hash: 1, variant: 0 });
    const B: Pick = Pick::Piece(Item { hash: 1, variant: 1 });

    #[test]
    fn a_piece_is_tried_on_after_a_moment() {
        let f = Fitting::default();
        assert_eq!(f.step(1_100, 1_000, Some(A), false, None), Step::Wait, "still scrolling");
        assert_eq!(f.step(1_100, 1_000, Some(A), false, Some(B)), Step::Wait, "the last one stays on until then");
        assert_eq!(f.step(1_220, 1_000, Some(A), false, Some(B)), Step::Try(A));
        assert_eq!(f.step(9_000, 1_000, Some(A), false, Some(A)), Step::Wait);
        assert_eq!(f.step(1_001, 1_000, Some(A), true, Some(B)), Step::End, "it is worn");
        assert_eq!(f.step(1_001, 1_000, None, false, Some(B)), Step::End);
    }

    #[test]
    fn what_was_refused_or_taken_off_waits_for_another_row() {
        let mut f = Fitting { rest: Some((A, Some("too much".to_string()))), again: 0 };
        assert_eq!(f.step(9_000, 0, Some(A), false, None), Step::End);
        assert_eq!((f.why(A), f.why(B)), (Some("too much"), None));
        assert_eq!(f.step(9_000, 0, Some(B), false, None), Step::Try(B));
        f = Fitting { rest: Some((A, None)), again: 9_100 };
        assert_eq!((f.step(9_000, 0, Some(A), false, None), f.why(A)), (Step::End, None));
        assert_eq!(f.step(9_000, 0, Some(B), false, None), Step::Wait, "not on every frame");
    }

    #[test]
    fn a_long_path_ends_with_the_open_page() {
        let titles = ["Wardrobe", "Footwear", "Shoes", "From NPCs", "Slip-ons & espadrilles"];
        assert_eq!(path(&titles[..4], 56), "Wardrobe  \u{203A}  Footwear  \u{203A}  Shoes  \u{203A}  From NPCs");
        assert_eq!(path(&titles, 56), "Shoes  \u{203A}  From NPCs  \u{203A}  Slip-ons & espadrilles");
        assert_eq!((path(&titles, 10), path(&titles[..1], 3), path(&[], 3)), (titles[4].into(), titles[0].into(), "".into()));
    }

    #[test]
    fn the_highlighted_row_is_always_on_the_screen() {
        for count in [0, 1, 5, ROWS, ROWS + 1, 40] {
            let mut top = 0;
            let rows = (0..count).chain((0..count).rev()).chain([count.saturating_sub(1), 0]);
            for row in rows {
                top = window(top, row, count);
                assert!(top <= row && row < top + ROWS, "{row} of {count} from {top}");
                assert!(top + ROWS <= count || top == 0, "no empty rows");
                assert!(row == 0 || top < row, "the one above is there");
                assert!(row + 1 >= count || row + 1 < top + ROWS, "the one below is there");
            }
        }
    }

    #[test]
    fn page_titles_are_short() {
        let w = from_index();
        let tops = w.branches(w.all(), Limit::NONE)[0].spot;
        assert_eq!(title_of(w, &Screen::Place(tops), "Tops"), "Tops");
        assert_eq!(title_of(w, &Screen::List(tops, Filter::NONE), "Everything here"), "Everything");
        assert!(title_of(w, &Screen::Outfits, &"Long ".repeat(20)).chars().count() <= TITLE_MAX + 1);
    }

    #[test]
    fn the_keys_say_what_they_do() {
        let w = from_index();
        let now = Now::default();
        let i = w.pieces.iter().position(|p| p.variants.len() > 1).unwrap() as u32;
        let page = |screen, search: &str| Open {
            id: 1,
            screen,
            title: String::new(),
            search: search.to_string(),
            version: 0,
            plain: false,
            entries: pages::entries(w, &now, &screen, search),
            top: 0,
        };
        let home = page(Screen::Tab(Tab::Wardrobe), "");
        let text = keys(&home, true, home.entries.first(), "", false, false, true);
        assert_eq!(
            text,
            "\u{2191} \u{2193}\tBrowse\t\u{2190} \u{2192}\tSection\tEnter\tOpen\tBackspace\tClose\nTab\tNext body part\tPgUp PgDn\tPage"
        );
        let found = page(Screen::Tab(Tab::Wardrobe), &format!("{:08x}", w.pieces[i as usize].hash));
        let text = keys(&found, true, found.entries.first(), "style", true, true, false);
        assert_eq!(text, "\u{2191} \u{2193}\tBrowse\t\u{2190} \u{2192}\tStyle\tEnter\tTake off\tBackspace\tErase\nDelete\tTake off");
        for screen in [Screen::Tab(Tab::Settings), Screen::Tab(Tab::Characters), Screen::SkinTones, Screen::Failed("x")] {
            let p = page(screen, "");
            for e in &p.entries {
                assert!(keys(&p, true, Some(e), "style", true, true, true).split(['\t', '\n']).count() <= 16, "no more than 8 keys");
            }
        }
    }

    #[test]
    fn reasons_are_sentences() {
        assert_eq!(sentence("this didn't load"), "This didn't load.");
        assert_eq!(sentence("Done."), "Done.");
    }
}
