//! What is on every page of the menu and what each row does. [`crate::menu`] shows it.

use alloc::format;
use alloc::rc::Rc;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use viper::appearance::Item;
use viper::menu::Row;
use viper::Model;

use crate::body::{self, Area};
use crate::brands::{BRANDS, GROUPS};
use crate::designs::Tint;
use crate::dress::{self, Part, Worn};
use crate::dump;
use crate::guise::{self, What};
use crate::hotkey;
use crate::icons::{self, Icon};
use crate::keeper;
use crate::layers::Mode;
use crate::names::{clip, count};
use crate::npcs::{NPCS, SECTIONS};
use crate::panel::{Kind, Mark};
use crate::people::{self, NAMES};
use crate::search;
use crate::settings::{self, Settings, Switch};
use crate::shelves::Shelf;
use crate::views::{self, View, FACE, WHOLE};
use crate::wardrobe::{Filter, Group, Limit, Look, Made, Piece, Spot, Wardrobe, Who, SKIN_TONE};

/// The most rows on one page; a search finds the others.
pub const MOST_ROWS: usize = 2_500;
/// A list with more rows than this can be limited to one color.
const SHORT: usize = 12;
/// The most letters there is room for in a row, next to it and under the list.
pub const LABEL_MAX: usize = 33;
pub const DETAIL_MAX: usize = 26;
pub const TEXT_MAX: usize = 150;

/// The pictures of what isn't a piece or a category.
mod icon {
    use crate::icons::Icon;

    pub const YOU: Icon = Icon::Art("person", 2);
    pub const SKIN: Icon = Icon::Art("palette", 5);
    pub const COLOR: Icon = Icon::Art("palette", 0);
    pub const WORN: Icon = Icon::Art("sparkles", 6);
    pub const ALL: Icon = Icon::Art("bags", 6);
    pub const OUTFIT: Icon = Icon::Art("hanger", 1);
    pub const OFF: Icon = Icon::Art("scissors", 8);
    pub const CLOTHES: Icon = Icon::Art("tee", 4);
    pub const NAME: Icon = Icon::Art("pen", 5);
    pub const KEY: Icon = Icon::Art("keyboard", 6);
    pub const BACK: Icon = Icon::Art("hanger", 3);
    pub const INFO: Icon = Icon::Art("question", 6);
    pub const WARNING: Icon = Icon::Art("broken", 8);
    pub const REPAIR: Icon = Icon::Art("wrench", 6);
    pub const FACE: Icon = Icon::Art("mirror", 1);
    pub const NEXT: Icon = Icon::Art("people", 7);
    pub const PLAY: Icon = Icon::Art("people", 4);
    pub const SHAPE: Icon = Icon::Art("person", 0);
    pub const WEIGHT: Icon = Icon::Art("burger", 5);
    pub const MUSCLE: Icon = Icon::Art("biceps", 0);
}

/// The sections of the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Wardrobe,
    Brands,
    Characters,
    Body,
    Settings,
}

impl Tab {
    pub const ALL: [Tab; 5] = [Tab::Wardrobe, Tab::Brands, Tab::Characters, Tab::Body, Tab::Settings];

    pub const fn name(self) -> &'static str {
        match self {
            Tab::Wardrobe => "Wardrobe",
            Tab::Brands => "Brands",
            Tab::Characters => "Characters",
            Tab::Body => "Skin & body",
            Tab::Settings => "Settings",
        }
    }
}

/// The categories of the section "Skin & body"; the others are clothes and what goes with them.
const BODY: [Shelf; 5] = [Shelf::Hair, Shelf::Beards, Shelf::Tattoos, Shelf::Makeup, Shelf::Nails];

/// A page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    /// The first page of a section.
    Tab(Tab),
    /// A category or a step inside one.
    Place(Spot),
    /// The pieces of a place in one list, or only some of them.
    List(Spot, Filter),
    /// What there is of a brand.
    Brand(u8),
    /// The colors and styles of a piece, for when the mod's own screen isn't there.
    Styles(u32),
    Worn,
    /// What was on lately.
    Recent,
    /// The outfits the player saved, one of them, and its name.
    Saved,
    SavedOne(u32),
    Rename(u32),
    Outfits,
    SkinTones,
    /// How the body is shaped, all of it or one part.
    Shape(Option<Area>),
    /// The keys that can open the menu.
    MenuKey,
    /// A page of characters.
    People(u8),
    /// What there is to do with one of them.
    Person(u16),
    /// The pages of characters with tattoos, and one of them.
    Ink(Option<u8>),
    /// The tattoos of one character.
    InkOf(u16),
    /// The game's list couldn't be read, and why.
    Failed(&'static str),
}

/// What Enter does on a row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    Nothing,
    Open(Screen),
    /// Puts the piece on in the color and style that is shown, or takes it off if it is worn like
    /// that.
    Piece(u32),
    /// Puts a piece on in this style.
    Style(u32, u32),
    /// Shows the list in the next color.
    Tint,
    TakeOff(Vec<u32>),
    Outfit(u32),
    /// Puts on all the tattoos a character has at once, in one of their looks.
    Ink(u16, u16),
    /// Turns the player into a character, or gives that one other clothes.
    Become(u16),
    /// Gives the main character the face, the body or all of somebody.
    Guise(u16, What),
    /// Shows the next look of somebody.
    GuiseLook(u16),
    /// How high a face of the other sex sits.
    FaceHeight,
    /// Gives the main character their own face or body back.
    OwnLook(What),
    Yourself,
    NextOutfit,
    Turn(Switch),
    /// How the menu looks, how big it is, how clear its glass is, how it sounds and what it calls the buttons.
    Look,
    Size,
    Glass,
    Sounds,
    Buttons,
    Layering,
    ClothesOf,
    KeepClothes,
    /// This key opens the menu from now on.
    MenuKey(&'static str),
    KeepNow,
    /// Saves what is worn as an outfit: a new one, or over this one.
    SaveOutfit(Option<u32>),
    /// Puts what is worn into the game's own wardrobe.
    Own,
    LoadOutfit(u32, Part),
    /// Calls it what was typed on the page.
    NameOutfit(u32),
    DropOutfit(u32),
    Repair,
    PutBack,
    Forget,
    Grab,
    Retry,
    /// Takes a photo of everything on the page that has none.
    Shoot,
    /// Deletes all photos, so that new ones are taken.
    DropPictures,
    /// The next ready-made body.
    BodyType,
    /// Puts a slider back in the middle, or all of them.
    Slide(usize),
    OwnBody,
}

/// A row.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub kind: Kind,
    pub icon: Icon,
    pub label: String,
    pub detail: String,
    pub mark: Mark,
    /// The text under the list.
    pub about: String,
    pub act: Act,
    /// What the camera shows.
    pub view: View,
}

impl Entry {
    fn new(kind: Kind, icon: Icon, label: impl Into<String>, act: Act) -> Self {
        let label = clip(&label.into(), LABEL_MAX);
        Entry { kind, icon, label, detail: String::new(), mark: Mark::None, about: String::new(), act, view: WHOLE }
    }

    fn page(icon: Icon, label: impl Into<String>, to: Screen) -> Self {
        Self::new(Kind::Page, icon, label, Act::Open(to))
    }

    fn action(icon: Icon, label: impl Into<String>, act: Act) -> Self {
        Self::new(Kind::Action, icon, label, act)
    }

    fn message(icon: Icon, label: impl Into<String>) -> Self {
        Self::new(Kind::Message, icon, label, Act::Nothing)
    }

    fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = detail.into();
        self
    }

    fn about(mut self, about: impl Into<String>) -> Self {
        self.about = about.into();
        self
    }

    fn mark(mut self, mark: Mark) -> Self {
        self.mark = mark;
        self
    }

    fn on(self, on: bool) -> Self {
        self.mark(if on { Mark::On } else { Mark::None })
    }

    fn view(mut self, view: View) -> Self {
        self.view = view;
        self
    }

    /// The piece to try on while the row is highlighted.
    pub fn piece(&self) -> Option<u32> {
        match self.act {
            Act::Piece(i) => Some(i),
            _ => None,
        }
    }

    /// The same for VIper's menu, which moves through the rows even if the mod draws them.
    pub fn row(&self) -> Row {
        let row = match self.kind {
            Kind::Page => Row::submenu(self.label.clone()),
            Kind::Switch(on) => Row::toggle(self.label.clone(), on),
            Kind::Action | Kind::Choice | Kind::Slider | Kind::Message => Row::action(self.label.clone()),
        };
        row.detail(self.detail.clone()).description(self.about.clone()).marked(matches!(self.mark, Mark::On | Mark::Loading))
    }
}

/// A saved outfit, as far as the pages show it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outline {
    pub n: u32,
    pub title: String,
    pub is_named: bool,
    pub pieces: usize,
    /// The player wears just this.
    pub is_on: bool,
}

/// What the pages depend on besides the wardrobe.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Now {
    pub worn: Worn,
    /// Whether the player is a woman, if that is known.
    pub female: Option<bool>,
    pub settings: Settings,
    /// There is something to put back.
    pub changed: bool,
    /// How many hash files are saved, while they are being saved.
    pub saving: Option<usize>,
    /// The characters there are.
    pub here: Rc<Vec<u16>>,
    /// Who the player is, and is about to be.
    pub model: Option<Model>,
    pub coming: Option<Model>,
    /// Which main character that is.
    pub lead: Option<usize>,
    /// Whether the player stays this character after loading.
    pub is_kept: bool,
    /// How many outfits of their own the character has, and the one they wear.
    pub outfits: (usize, usize),
    /// Whether there is anything to forget.
    pub remembers: bool,
    /// Whether the game can have several pieces of one kind on.
    pub adds: bool,
    /// The mod's own screen isn't there, so VIper draws the menu.
    pub plain: bool,
    /// The names have photos beside them.
    pub photos: bool,
    /// The pieces had on lately, the newest first.
    pub recent: Vec<u32>,
    /// The saved outfits of this character.
    pub saved: Vec<Outline>,
    /// The shape of the body, or why it can't be changed.
    pub body: Option<Result<body::Seen, &'static str>>,
    /// What opens the menu.
    pub key: String,
    /// Whose face and body the main character has.
    pub guise: guise::Seen,
}

impl Now {
    /// What the menu is limited to.
    pub fn limit(&self) -> Limit {
        Limit { female: self.female.filter(|_| self.settings.only_my_fit), upto: self.settings.clothes_of }
    }

    /// The style a piece is worn in.
    pub fn worn_in(&self, hash: u32) -> Option<u32> {
        self.worn.items.iter().find(|i| i.hash == hash).map(|i| i.variant)
    }

    /// Whether a piece (in this style, if given) is worn.
    pub fn mark(&self, hash: u32, style: Option<u32>) -> Mark {
        let is = |i: &Item| i.hash == hash && style.is_none_or(|s| s == i.variant);
        if self.worn.loading.iter().any(is) {
            Mark::Loading
        } else if self.worn.items.iter().any(is) {
            Mark::On
        } else {
            Mark::None
        }
    }

    /// The shape of the body, if it can be changed.
    fn shape(&self) -> Option<body::Seen> {
        self.body.and_then(Result::ok)
    }

    /// Whether the player looks like themselves.
    fn is_self(&self) -> bool {
        self.model.is_some_and(|m| people::lead_of(m).is_some_and(|l| self.lead.is_none_or(|lead| lead == l)))
    }
}

const fn word(mark: Mark) -> &'static str {
    match mark {
        Mark::None | Mark::Number(_) => "",
        Mark::On => "on",
        Mark::Loading => "loading",
    }
}

/// Where a row leads: past steps with only one way on, and straight to the pieces at the end.
pub fn target(w: &Wardrobe, now: &Now, screen: Screen) -> Screen {
    match screen {
        Screen::Place(spot) => match w.descend(spot, now.limit()) {
            (spot, branches) if branches.is_empty() => Screen::List(spot, Filter::NONE),
            (spot, _) => Screen::Place(spot),
        },
        Screen::Brand(b) if made(w, now, b).is_none_or(|m| m.kinds.len() < 2 || m.rows <= SHORT) => {
            Screen::List(w.all(), Filter::of_brand(b))
        }
        _ => screen,
    }
}

/// What the empty search field of a page says; `None` if nothing can be typed there.
pub fn hint(screen: &Screen) -> Option<&'static str> {
    match screen {
        Screen::Tab(Tab::Wardrobe | Tab::Body) => Some("Search everything"),
        Screen::Tab(Tab::Brands) => Some("Search a brand, like Eris or Nike"),
        Screen::Tab(Tab::Characters) => Some("Search everyone by name"),
        Screen::Place(_) | Screen::List(..) | Screen::Brand(_) => Some("Search a color, a style or a hash"),
        Screen::Outfits => Some("Search a name or a hash"),
        Screen::People(_) => Some("Search a name"),
        Screen::Ink(_) => Some("Search a name, like Dwnply"),
        Screen::Rename(_) => Some("A name for this outfit"),
        Screen::Tab(Tab::Settings) | Screen::MenuKey | Screen::Styles(_) | Screen::Worn | Screen::Recent | Screen::Saved | Screen::SavedOne(_) | Screen::SkinTones | Screen::Shape(_) | Screen::InkOf(_) | Screen::Person(_) | Screen::Failed(_) => None,
    }
}

/// The rows of a page.
pub fn entries(w: &Wardrobe, now: &Now, screen: &Screen, search: &str) -> Vec<Entry> {
    let words = search::words(search);
    match *screen {
        Screen::Tab(Tab::Wardrobe | Tab::Body) if !words.is_empty() => {
            let mut out = inked_named(w, now, &words);
            let found = list(w, now, w.all(), Filter::NONE, &words, true);
            // Not "nothing found" under somebody.
            out.extend(found.into_iter().filter(|e| e.kind != Kind::Message));
            if out.is_empty() { list(w, now, w.all(), Filter::NONE, &words, true) } else { out }
        }
        Screen::Place(spot) if !words.is_empty() => list(w, now, spot, Filter::NONE, &words, false),
        Screen::Ink(section) if section.is_some() || !words.is_empty() => inked(w, now, section, &words),
        Screen::Ink(_) => inked_sections(w, now),
        Screen::InkOf(who) => tattoos_of(w, now, who),
        Screen::Brand(b) if !words.is_empty() => list(w, now, w.all(), Filter::of_brand(b), &words, false),
        Screen::Tab(Tab::Characters) if !words.is_empty() => characters(now, None, &words),
        Screen::Tab(Tab::Wardrobe) => wardrobe(w, now),
        Screen::Tab(Tab::Brands) => brands(w, now, &words),
        Screen::Tab(Tab::Characters) => cast(now),
        Screen::Tab(Tab::Body) => body(w, now),
        Screen::Tab(Tab::Settings) => settings(now),
        Screen::Place(spot) => place(w, now, spot),
        Screen::List(spot, filter) => list(w, now, spot, filter, &words, false),
        Screen::Brand(b) => brand(w, now, b),
        Screen::Styles(i) => styles(w, now, i),
        Screen::Worn => worn(w, now),
        Screen::Recent => recent(w, now),
        Screen::Saved => saved(now),
        Screen::SavedOne(n) => saved_one(now, n),
        Screen::Rename(n) => rename(now, n, search),
        Screen::MenuKey => menu_keys(now),
        Screen::Outfits => outfits(w, now, &words),
        Screen::SkinTones => skin_tones(w, now),
        Screen::Shape(None) => shape(now),
        Screen::Shape(Some(area)) => shape_of(now, area),
        Screen::People(section) => characters(now, Some(section), &words),
        Screen::Person(who) => person(now, who),
        Screen::Failed(why) => vec![
            Entry::message(icon::WARNING, "The clothing list can't be read").about(format!("Why: {why}.")),
            Entry::action(icon::REPAIR, "Try again", Act::Retry).about("Reads the game's clothing list again."),
        ],
    }
}

/// The categories of a section that have something for this body.
fn shelves(w: &Wardrobe, now: &Now, of_body: bool) -> Vec<Entry> {
    let limit = now.limit();
    let mut out = Vec::new();
    for b in w.branches(w.all(), limit) {
        let Some(shelf) = w.pieces[b.spot.from as usize].shelf().filter(|s| BODY.contains(s) == of_body) else { continue };
        let (_, inside) = w.descend(b.spot, limit);
        let inside: Vec<&str> = inside.iter().map(|b| b.label.as_str()).collect();
        out.push(
            Entry::page(icons::of_shelf(shelf), b.label.clone(), Screen::Place(b.spot))
                .detail(count(b.count(limit)))
                .on(!w.worn_at(b.spot, &now.worn.items).is_empty())
                .about(contents(&inside))
                .view(view_of(w, b.spot)),
        );
    }
    out
}

fn view_of(w: &Wardrobe, spot: Spot) -> View {
    views::of_places(w.pieces[spot.from as usize..spot.to as usize].iter().filter_map(|p| p.place))
}

fn wardrobe(w: &Wardrobe, now: &Now) -> Vec<Entry> {
    let on = w.worn_at(w.all(), &now.worn.items).len();
    let mut out = vec![Entry::page(icon::WORN, "Wearing now", Screen::Worn)
        .detail(if now.plain { count(on) } else { String::new() })
        .mark(if on > 0 { Mark::Number(on as u32) } else { Mark::None })
        .about("Everything you have on, with hair, tattoos and jewelry. Enter takes a piece off.")];
    out.push(Entry::page(icon::OUTFIT, "My outfits", Screen::Saved).detail(count(now.saved.len())).about("Save what you wear, look at your outfits and put them on again."));
    if !now.recent.is_empty() {
        out.push(Entry::page(icon::WORN, "Recently worn", Screen::Recent).about("Everything you had on lately, the newest first. Find a piece again here."));
    }
    out.extend(shelves(w, now, false));
    out.push(
        Entry::page(icon::OUTFIT, "Complete outfits", Screen::Outfits)
            .detail(count(w.outfits_for(now.limit(), &[]).len()))
            .about("The game's ready-made outfits, for all your clothes at once. Hair and tattoos stay."),
    );
    if now.plain {
        let more = [
            (Icon::Brand(0), Tab::Brands, "What there is of Eris, Heat and all the other brands."),
            (icon::YOU, Tab::Characters, "Turn into anyone in the game, and back."),
            (icon::SKIN, Tab::Body, "Skin tone, hair, beards, tattoos, makeup and nails."),
            (icon::REPAIR, Tab::Settings, "How clothes layer, the camera, and what is kept."),
        ];
        out.extend(more.map(|(icon, tab, about)| Entry::page(icon, tab.name(), Screen::Tab(tab)).about(about)));
    }
    out
}

fn body(w: &Wardrobe, now: &Now) -> Vec<Entry> {
    let tone = tones(w).position(|p| now.worn_in(p.hash).is_some());
    let shape = now.shape().map(|s| s.shape);
    let mut out = vec![
        Entry::page(icon::SHAPE, "Body shape", Screen::Shape(None))
            .detail(shape.map_or("", |s| s.type_name()))
            .on(shape.is_some_and(|s| !s.is_own()))
            .about("Weight, muscle and every part of the body on its own. It stays that way after loading."),
        Entry::page(icon::SKIN, "Skin tone", Screen::SkinTones)
        .detail(tone.map_or_else(|| "your own".to_string(), |i| format!("{} of {}", i + 1, tones(w).count())))
        .on(tone.is_some())
        .about("The color of your body. The face keeps its own, so some tones fit better than others."),
    ];
    out.extend(shelves(w, now, true));
    out
}

/// A slider of the body.
fn slider(now: &Now, icon: Icon, i: usize, about: &str) -> Entry {
    let at = now.shape().map_or(0, |s| s.shape.at(i));
    Entry::new(Kind::Slider, icon, body::slider_name(i), Act::Slide(i)).detail(format!("{at}")).about(about)
}

const fn icon_of(area: Area) -> Icon {
    match area {
        Area::Chest => Icon::Art("tank", 1),
        Area::Belly => Icon::Art("hourglass", 7),
        Area::Hips => Icon::Art("shorts", 4),
        Area::Legs => Icon::Art("pants", 2),
        Area::Arms => Icon::Art("biceps", 5),
        Area::Back => Icon::Art("person", 6),
    }
}

/// The page for the shape of the whole body.
fn shape(now: &Now) -> Vec<Entry> {
    let seen = match now.body {
        Some(Ok(seen)) => seen,
        // Jason and Lucia can always be shaped, unless the game has their body busy.
        Some(Err(body::NO_BODY)) if now.model.and_then(dress::female_lead).is_some() => {
            return vec![Entry::message(icon::INFO, "Not right now").about("Put down what you carry, wait a moment, then open this page again.")];
        }
        Some(Err(why)) => return vec![Entry::message(icon::WARNING, "Not on this body").about(why)],
        None => return vec![Entry::message(icon::INFO, "Nobody to shape right now")],
    };
    let mut out = vec![
        Entry::new(Kind::Choice, Icon::Art("people", 4), "Body type", Act::BodyType)
            .detail(seen.shape.type_name())
            .about("Ready-made bodies. Left and right go through them; the sliders below change them further."),
        slider(now, icon::WEIGHT, body::WEIGHT, "Fat on the whole body. Left makes you thinner, right heavier. Enter puts it back in the middle."),
        slider(now, icon::MUSCLE, body::MUSCLE, "Muscle on the whole body. Enter puts it back in the middle."),
    ];
    for area in Area::ALL {
        let parts: Vec<&str> = parts_of(seen.sliders, area).map(|(_, p)| p.name).collect();
        if !parts.is_empty() {
            let moved = seen.shape.moved(area);
            let page = Entry::page(icon_of(area), area.name(), Screen::Shape(Some(area)));
            let page = page.detail(if moved > 0 { format!("{moved} changed") } else { String::new() });
            out.push(page.on(moved > 0).about(contents(&parts)).view(views::of_area(area)));
        }
    }
    out.push(
        Entry::action(icon::BACK, "Back to your own body", Act::OwnBody)
            .detail(if seen.shape.is_own() { "nothing changed" } else { "" })
            .about("Puts every slider back in the middle."),
    );
    out
}

fn parts_of(sliders: u64, area: Area) -> impl Iterator<Item = (usize, &'static body::Part)> {
    body::PARTS.iter().enumerate().filter(move |(i, p)| p.area == area && sliders >> i & 1 == 1)
}

fn shape_of(now: &Now, area: Area) -> Vec<Entry> {
    let sliders = now.shape().map_or(0, |s| s.sliders);
    let mut out: Vec<Entry> = parts_of(sliders, area)
        .map(|(i, _)| slider(now, icon_of(area), i, "Left is less, right is more. Enter puts it back in the middle.").view(views::of_area(area)))
        .collect();
    if out.is_empty() {
        out.push(Entry::message(icon::INFO, "Nothing to shape here"));
    }
    out
}

fn tones(w: &Wardrobe) -> impl Iterator<Item = &Piece> {
    w.pieces.iter().filter(|p| p.kind == SKIN_TONE)
}

fn skin_tones(w: &Wardrobe, now: &Now) -> Vec<Entry> {
    let on: Vec<u32> = tones(w).map(|p| p.hash).filter(|h| now.worn_in(*h).is_some()).collect();
    let mut out =
        vec![Entry::action(icon::YOU, "Your own", Act::TakeOff(on.clone())).on(on.is_empty()).about("The skin your character came with.")];
    out.extend(w.pieces.iter().enumerate().filter(|(_, p)| p.kind == SKIN_TONE).enumerate().map(|(n, (i, p))| {
        Entry::action(icon::SKIN, format!("Skin tone {}", n + 1), Act::Piece(i as u32))
            .detail(word(now.mark(p.hash, None)))
            .mark(now.mark(p.hash, None))
            .about(format!("Changes the color of your body. Hash 0x{:08X}", p.hash))
    }));
    out
}

/// What is in a category, for the text under the list: "T-shirts, shirts, tank tops".
fn contents(inside: &[&str]) -> String {
    let mut out = String::new();
    for (i, name) in inside.iter().enumerate() {
        // A single letter is a word of its own ("T-shirts").
        let mut c = name.chars();
        let small = match (c.next(), c.next()) {
            (Some(a), Some(b)) if i > 0 && b.is_lowercase() => a.to_lowercase().collect::<String>() + &name[a.len_utf8()..],
            _ => name.to_string(),
        };
        if out.chars().count() + small.chars().count() + 2 > TEXT_MAX - 10 {
            return out + " and more.";
        }
        if i > 0 {
            out += ", ";
        }
        out += &small;
    }
    if out.is_empty() {
        return "Everything in one list. Type to search.".to_string();
    }
    out.push('.');
    out
}

fn place(w: &Wardrobe, now: &Now, spot: Spot) -> Vec<Entry> {
    let limit = now.limit();
    let branches = w.branches(spot, limit);
    let all: usize = branches.iter().map(|b| b.count(limit)).sum();
    let mut out = vec![Entry::page(icon::ALL, "Everything here", Screen::List(spot, Filter::NONE))
        .detail(count(all))
        .about("All of it in one list. Type to search it.")
        .view(view_of(w, spot))];
    if spot.depth == 1 && w.pieces[spot.from as usize].shelf() == Some(Shelf::Tattoos) {
        out.push(
            Entry::page(icon::YOU, "By character", Screen::Ink(None))
                .detail(count(w.inked.len()))
                .about("Whose tattoos they are. Put on all that somebody has, or only one of them."),
        );
    }
    out.extend(branches.into_iter().map(|b| {
        let about = match b.group {
            None | Some(Group::Own | Group::Npc) => "",
            Some(Group::Big | Group::Child) => "Made for very heavy people. It looks odd on others without a body mod.",
        };
        Entry::page(b.icon(&w.pieces[b.spot.from as usize]), b.label.clone(), Screen::Place(b.spot))
            .detail(count(b.count(limit)))
            .on(!w.worn_at(b.spot, &now.worn.items).is_empty())
            .about(about)
            .view(view_of(w, b.spot))
    }));
    out.extend(take_off(w, now, spot, None));
    out
}

/// What of a brand there is for the player.
fn made(w: &Wardrobe, now: &Now, brand: u8) -> Option<Made> {
    w.brands(now.limit()).into_iter().find(|m| m.brand == brand)
}

/// What a kind of clothes is called, and where the camera looks for it.
fn kind_at(w: &Wardrobe, spot: Spot) -> (&'static str, View) {
    let p = &w.pieces[spot.from as usize];
    (p.page(), p.place.map_or(WHOLE, views::of_place))
}

/// The brands: the ones with the most first, or those a search finds and then their clothes.
fn brands(w: &Wardrobe, now: &Now, words: &[String]) -> Vec<Entry> {
    let row = |m: Made| {
        let (name, like) = BRANDS[usize::from(m.brand)];
        let kinds: Vec<&str> = m.kinds.iter().map(|k| kind_at(w, k.0).0).collect();
        let full = format!("like {like} \u{B7} {}", count(m.rows));
        let detail = match like {
            "" => count(m.rows),
            _ if full.chars().count() <= DETAIL_MAX => full,
            _ => format!("like {like}"),
        };
        let is_on = !w.worn_of(w.all(), Some(m.brand), &now.worn.items).is_empty();
        Entry::page(Icon::Brand(m.brand), name, Screen::Brand(m.brand)).detail(detail).on(is_on).about(contents(&kinds))
    };
    let fits = |m: &Made| {
        let (name, like) = BRANDS[usize::from(m.brand)];
        let text = format!("{name} {like}").to_lowercase();
        words.iter().all(|word| text.contains(word.as_str()))
    };
    let mut out: Vec<Entry> = w.brands(now.limit()).into_iter().filter(fits).map(row).collect();
    if !words.is_empty() {
        out.extend(list(w, now, w.all(), Filter::NONE, words, true));
    }
    out
}

/// What a brand makes, by kind.
fn brand(w: &Wardrobe, now: &Now, b: u8) -> Vec<Entry> {
    let Some(made) = made(w, now, b) else {
        return vec![Entry::message(icon::INFO, "Nothing for your character").about("This brand makes nothing that fits.")];
    };
    let filter = Filter::of_brand(b);
    let all = if b < GROUPS { format!("Everything by {}", BRANDS[usize::from(b)].0) } else { "Everything here".to_string() };
    let mut out = vec![Entry::page(Icon::Brand(b), all, Screen::List(w.all(), filter))
        .detail(count(made.rows))
        .about("All of it in one list. Type to search it.")];
    out.extend(made.kinds.iter().map(|(spot, rows)| {
        let (name, view) = kind_at(w, *spot);
        let place = w.pieces[spot.from as usize].place;
        Entry::page(place.map_or(Icon::None, |p| icons::of_page(p, "", name)), name, Screen::List(*spot, filter))
            .detail(count(*rows))
            .on(!w.worn_of(*spot, Some(b), &now.worn.items).is_empty())
            .view(view)
    }));
    out.extend(take_off(w, now, w.all(), Some(b)));
    out
}

/// The last row of a place where something is worn, or something of a brand.
fn take_off(w: &Wardrobe, now: &Now, spot: Spot, brand: Option<u8>) -> Option<Entry> {
    let worn = w.worn_of(spot, brand, &now.worn.items);
    if worn.is_empty() {
        return None;
    }
    let names: Vec<&str> = worn.iter().map(|(i, _)| w.pieces[*i as usize].label.as_str()).collect();
    let act = Act::TakeOff(worn.iter().map(|(_, i)| i.hash).collect());
    let view = views::of_places(worn.iter().filter_map(|(i, _)| w.pieces[*i as usize].place));
    Some(Entry::action(icon::OFF, "Take off what I wear here", act).about(contents(&names)).view(view))
}

/// The row that takes the photos of a whole list.
fn shoot(now: &Now, view: View) -> Option<Entry> {
    let row = Entry::action(Icon::Art("camera", 5), "Take pictures of these", Act::Shoot)
        .about("Goes through this list and takes a picture of everything that has none yet. Any key stops it.");
    now.photos.then(|| row.view(view))
}

fn list(w: &Wardrobe, now: &Now, spot: Spot, filter: Filter, words: &[String], everywhere: bool) -> Vec<Entry> {
    let limit = now.limit();
    let (found, all) = w.list(spot, words, filter, MOST_ROWS, limit);
    let mut out = Vec::with_capacity(found.len() + 2);
    // While one is chosen the row stays, or nobody would know why the rest is missing.
    if filter.tint.is_some() || words.is_empty() && all > SHORT && w.tints(spot, filter.brand, limit).len() > 1 {
        out.push(
            Entry::new(Kind::Choice, icon::COLOR, "Color", Act::Tint)
                .detail(filter.tint.map_or("Any", Tint::name))
                .about("Shows only what there is in one color. Left and right change it.")
                .view(view_of(w, spot)),
        );
    }
    out.extend(found.iter().map(|&i| piece(w, now, i, everywhere)));
    if words.is_empty() && !found.is_empty() {
        out.extend(shoot(now, view_of(w, spot)));
    }
    if all > found.len() {
        out.push(
            Entry::message(icon::INFO, format!("{} more", count(all - found.len())))
                .about("Type a color, a style, a name or a hash to find them."),
        );
    }
    if words.is_empty() {
        out.extend(take_off(w, now, spot, filter.brand));
    } else if found.is_empty() {
        out.push(match w.list(spot, words, filter, 0, Limit::NONE).1 {
            0 => Entry::message(icon::INFO, "Nothing found").about("Try fewer letters, another word, or a hash like 0x1A2B3C4D."),
            n => Entry::message(icon::INFO, "Nothing for your character")
                .about(format!("{} left out. See \"Show clothes for\" and \"Only what fits my character\" in the settings.", count(n))),
        });
    }
    out
}

/// What the looks of a piece differ in, and how many colors and styles there are.
pub fn looks_of(w: &Wardrobe, i: u32, limit: Limit) -> (&'static str, String) {
    let colors: Vec<&Piece> = w.choices(i, limit).map(|c| &w.pieces[c]).collect();
    let styles = colors.iter().map(|p| p.variants.len()).max().unwrap_or(0);
    match (colors.len(), styles) {
        (0 | 1, 0 | 1) => ("", String::new()),
        (0 | 1, n) => ("style", format!("{n} styles")),
        (n, 0 | 1) => ("color", format!("{n} colors")),
        (n, k) => ("look", format!("{n} colors, {k} styles")),
    }
}

fn piece(w: &Wardrobe, now: &Now, i: u32, everywhere: bool) -> Entry {
    let p = &w.pieces[i as usize];
    // Whichever of its colors that is.
    let marks = || w.pieces[w.colors(i)].iter().map(|p| now.mark(p.hash, None));
    let mark = marks().find(|m| *m == Mark::Loading).or_else(|| marks().find(|m| *m == Mark::On)).unwrap_or(Mark::None);
    let (_, looks) = looks_of(w, i, now.limit());
    // VIper's menu has no left and right: there Enter leads to the colors and styles.
    let enter = match (now.plain, mark, looks.is_empty()) {
        (false, ..) => "",
        (_, Mark::None, _) => "Enter puts it on. ",
        (.., true) => "Enter takes it off. ",
        _ => "Enter shows its colors and styles. ",
    };
    let detail = match (mark, everywhere) {
        (Mark::On | Mark::Loading, _) => word(mark).to_string(),
        (_, true) => p.shelf().map_or("", |s| s.title()).to_string(),
        _ => looks,
    };
    Entry::action(p.icon(), p.label.clone(), Act::Piece(i))
        .detail(detail)
        .mark(mark)
        .about(about(now, p, enter))
        .view(p.place.map_or(WHOLE, views::of_place))
}

/// The text under a piece: its hash, where it belongs and the game's name for it.
pub fn about(now: &Now, p: &Piece, before: &str) -> String {
    let mut out = format!("{before}Hash 0x{:08X}", p.hash);
    if !p.path().is_empty() {
        out += &format!(", {}", p.path());
    }
    out += match p.whose() {
        _ if p.place.is_none() => "",
        Group::Own | Group::Npc => "",
        Group::Big => ", for big bodies",
        Group::Child => ", for children",
    };
    // Else it is made for the player's body anyway.
    let female = now.limit().female;
    if female.is_none() || !p.who.suits(female) {
        out += match p.who {
            Who::Man => ", for men",
            Who::Woman => ", for women",
            Who::Anyone => "",
        };
    }
    if !p.raw.is_empty() {
        out += &format!(", {}", p.raw);
    }
    clip(&out, TEXT_MAX)
}

fn styles(w: &Wardrobe, now: &Now, i: u32) -> Vec<Entry> {
    let Some(p) = w.pieces.get(i as usize) else { return Vec::new() };
    let view = p.place.map_or(WHOLE, views::of_place);
    let row = |(at, style): Look| {
        let hash = w.pieces[at as usize].hash;
        let mark = now.mark(hash, Some(style));
        Entry::action(p.icon(), w.look_name((at, style)), Act::Style(at, style))
            .detail(word(mark))
            .mark(mark)
            .about(format!("Enter puts it on like this. Hash 0x{hash:08X}, style 0x{style:08X}"))
            .view(view)
    };
    let mut out: Vec<Entry> = w.looks(i, now.limit()).into_iter().map(row).collect();
    let on: Vec<u32> = w.pieces[w.colors(i)].iter().map(|p| p.hash).filter(|h| now.worn_in(*h).is_some()).collect();
    if !on.is_empty() {
        out.push(Entry::action(icon::OFF, "Take it off", Act::TakeOff(on)).about(p.label.clone()).view(view));
    }
    out
}

fn worn(w: &Wardrobe, now: &Now) -> Vec<Entry> {
    let on = w.worn_at(w.all(), &now.worn.items);
    if on.is_empty() {
        let why = "The game is changing your clothes, or you wear nothing the wardrobe has.";
        return vec![Entry::message(icon::INFO, "Nothing to show").about(why)];
    }
    on.into_iter()
        .map(|(i, _)| {
            let e = piece(w, now, i, true);
            let shelf = w.pieces[i as usize].shelf().map_or("", |s| s.title());
            Entry { detail: shelf.to_string(), ..e }
        })
        .collect()
}

fn saved(now: &Now) -> Vec<Entry> {
    let mut out = vec![Entry::action(icon::OUTFIT, "Save what I wear now", Act::SaveOutfit(None)).about("Makes a new outfit of everything you have on.")];
    if now.is_self() {
        out.push(
            Entry::action(icon::CLOTHES, "Put these in the game's wardrobe", Act::Own)
                .about("The wardrobe in the safe house only saves outfits of clothes you own. This makes what you wear yours for good."),
        );
    }
    out.extend(now.saved.iter().map(|o| {
        let detail = if o.is_on { "on".to_string() } else { format!("{} pieces", o.pieces) };
        Entry::page(icon::OUTFIT, o.title.clone(), Screen::SavedOne(o.n)).detail(detail).on(o.is_on)
    }));
    out
}

fn outline(now: &Now, n: u32) -> Option<&Outline> {
    now.saved.iter().find(|o| o.n == n)
}

fn deleted() -> Vec<Entry> {
    vec![Entry::message(icon::INFO, "This outfit was deleted")]
}

fn saved_one(now: &Now, n: u32) -> Vec<Entry> {
    if outline(now, n).is_none() {
        return deleted();
    }
    vec![
        Entry::action(icon::OUTFIT, "Put it on", Act::LoadOutfit(n, Part::All)).about("Everything you had on when you saved it, with hair, makeup and tattoos."),
        Entry::action(icon::CLOTHES, "Put on only the clothes", Act::LoadOutfit(n, Part::Clothes)).about("The clothes and accessories. Your hair, makeup and tattoos stay."),
        Entry::page(icon::NAME, "Rename it", Screen::Rename(n)),
        Entry::action(icon::REPAIR, "Save over it", Act::SaveOutfit(Some(n))).about("This outfit becomes what you wear now."),
        Entry::action(icon::OFF, "Delete it", Act::DropOutfit(n)),
    ]
}

fn rename(now: &Now, n: u32, typed: &str) -> Vec<Entry> {
    let Some(o) = outline(now, n) else { return deleted() };
    match keeper::name_from(typed) {
        Some(name) => vec![Entry::action(icon::NAME, format!("Call it {name}"), Act::NameOutfit(n))],
        None if o.is_named => {
            vec![Entry::action(icon::BACK, format!("Call it Outfit {n} again"), Act::NameOutfit(n)).about("Or type another name.")]
        }
        None => vec![Entry::message(icon::NAME, "Type a name").about("What you type shows above the list. Enter saves it.")],
    }
}

fn recent(w: &Wardrobe, now: &Now) -> Vec<Entry> {
    let out: Vec<Entry> = now.recent.iter().filter(|h| w.is_listed(**h)).filter_map(|h| w.index_of(*h)).map(|i| piece(w, now, i, true)).collect();
    if out.is_empty() {
        return vec![Entry::message(icon::INFO, "Nothing yet").about("What you put on shows up here.")];
    }
    out
}

fn outfits(w: &Wardrobe, now: &Now, words: &[String]) -> Vec<Entry> {
    let found = w.outfits_for(now.limit(), words);
    let more = found.len().saturating_sub(MOST_ROWS);
    let mut out: Vec<Entry> = found
        .into_iter()
        .take(MOST_ROWS)
        .map(|i| {
            let o = &w.outfits[i as usize];
            let text = format!("Hash 0x{:08X} {}", o.hash, o.raw);
            let on = !o.items.is_empty() && o.items.iter().all(|i| now.worn.items.contains(i));
            Entry::action(icon::OUTFIT, o.label.clone(), Act::Outfit(i))
                .detail(if on { "on".to_string() } else { format!("{} pieces", o.items.len()) })
                .on(on)
                .about(clip(text.trim_end(), TEXT_MAX))
        })
        .collect();
    if words.is_empty() && !out.is_empty() {
        out.extend(shoot(now, WHOLE));
    }
    if more > 0 {
        out.push(Entry::message(icon::INFO, format!("{} more", count(more))).about("Type a name or a hash to find them."));
    }
    if out.is_empty() {
        out.push(Entry::message(icon::INFO, "Nothing found").about("Try fewer letters or another word."));
    }
    out
}

/// The first page of the characters.
fn cast(now: &Now) -> Vec<Entry> {
    let mut out = Vec::new();
    let own = now.lead.map_or("yourself", |l| NAMES[l]);
    if now.is_self() {
        out.push(
            Entry::message(icon::YOU, format!("You are {own}"))
                .about(format!("Pick anyone below. {own} can have their face, their body or their whole look, or you play as them.")),
        );
        out.extend(own_again(now));
    } else {
        let who = now.model.map_or("somebody", people::name_of);
        let stays = match now.is_kept {
            true => "and will be after loading, too",
            false => "until the game loads again",
        };
        out.push(
            Entry::action(icon::YOU, format!("Be {own} again"), Act::Yourself)
                .detail(if now.coming.is_some() { "loading" } else { "" })
                .about(format!("You are {who} now, {stays}. Enter turns you back into {own}, with your own face and clothes.")),
        );
    }
    let (all, at) = now.outfits;
    if all > 1 {
        out.push(
            Entry::action(icon::OUTFIT, "Their next outfit", Act::NextOutfit)
                .detail(format!("{} of {all}", at % all + 1))
                .about("What the game dresses this character in. The wardrobe works for them as well."),
        );
    }
    for (i, n) in people::sections(&now.here) {
        let (name, animals) = SECTIONS[usize::from(i)];
        let about = match animals {
            true => "Animals can walk and run, but they can't wear clothes, drive or shoot.",
            false => "Enter shows them. Type to search all characters at once.",
        };
        let has_you = now.model.and_then(people::find).is_some_and(|w| NPCS[usize::from(w)].2 == i);
        out.push(Entry::page(icons::of_section(i), name, Screen::People(i)).detail(count(n)).on(has_you).about(about));
    }
    out
}

fn characters(now: &Now, section: Option<u8>, words: &[String]) -> Vec<Entry> {
    let found = people::list(&now.here, section, words);
    if found.is_empty() {
        return vec![Entry::message(icon::INFO, "Nobody found").about("Try fewer letters, or a word like police, nurse or dog.")];
    }
    found
        .into_iter()
        .map(|i| {
            let (hash, raw, page, label) = NPCS[usize::from(i)];
            let is = |m: Option<Model>| m.is_some_and(|m| m.hash() == hash);
            let (mark, detail) = match (is(now.coming), is(now.model)) {
                (true, _) => (Mark::Loading, "loading"),
                (_, true) => (Mark::On, "you"),
                // A search goes through all pages: say which one this is from.
                _ if section.is_none() => (Mark::None, SECTIONS[usize::from(page)].0),
                _ => (Mark::None, ""),
            };
            let has_page = has_page(now, i);
            let (mark, detail) = match borrowed(now, i) {
                Some(b) if has_page && mark == Mark::None => b,
                _ => (mark, detail),
            };
            let enter = match (is(now.model), now.outfits.0 > 1) {
                (true, true) => "Enter gives them the next of their own outfits.",
                (true, false) => "This is you now.",
                _ if has_page => "Enter shows what you can take from them.",
                _ => "Enter turns you into this character.",
            };
            let name = if raw.is_empty() { String::new() } else { format!(", {raw}") };
            let row = match has_page {
                true => Entry::page(icons::of_section(page), label, Screen::Person(i)),
                false => Entry::action(icons::of_section(page), label, Act::Become(i)),
            };
            row.detail(clip(detail, DETAIL_MAX))
                .mark(mark)
                .about(clip(&format!("{enter} Model 0x{hash:016X}{name}"), TEXT_MAX))
        })
        .collect()
}

/// Whether somebody has a page of their own: there is more to do with them than turning into them. The
/// main characters can't have each other's face: the game has each only once, and it sits higher on Jason.
fn has_page(now: &Now, who: u16) -> bool {
    let model = people::model_of(who);
    !people::is_animal(who) && now.model != Some(model) && people::lead_of(model).is_none()
}

/// What the main character has from somebody, for their row.
fn borrowed(now: &Now, who: u16) -> Option<(Mark, &'static str)> {
    let of = |m: Option<Model>| now.is_self() && m == Some(people::model_of(who));
    if now.guise.coming.is_some_and(|c| c.0 == who) {
        return Some((Mark::Loading, "loading"));
    }
    match (of(now.guise.face), of(now.guise.body)) {
        (true, true) => Some((Mark::On, "face and body")),
        (true, false) => Some((Mark::On, "their face")),
        (false, true) => Some((Mark::On, "their body")),
        (false, false) => None,
    }
}

/// The rows that give a main character their own face and body back.
fn own_again(now: &Now) -> Vec<Entry> {
    let (Some(own), true) = (now.lead.map(|l| NAMES[l]), now.is_self()) else { return Vec::new() };
    let row = |label: String, whose: &str, what: What, stays: &str| {
        Entry::action(icon::BACK, label, Act::OwnLook(what))
            .detail(clip(whose, DETAIL_MAX))
            .about(clip(&format!("Gives {own} their own {stays}"), TEXT_MAX))
    };
    let (face, body) = (now.guise.face.map(people::name_of), now.guise.body.map(people::name_of));
    let mut out = Vec::new();
    if let (Some(a), Some(_)) = (face, body) {
        out.push(row(format!("{own}'s own face and body"), a, What::Look, "face and body back. Clothes you chose since then stay on."));
    }
    if let Some(name) = face {
        out.push(row(format!("{own}'s own face"), name, What::Face, "face back. Everything else stays as it is.").view(FACE));
    }
    if let Some(name) = body {
        out.push(row(format!("{own}'s own body"), name, What::Body, "body back. The face and the clothes stay as they are."));
    }
    if let Some(at) = now.guise.height {
        out.push(
            Entry::new(Kind::Slider, icon::FACE, "Height of the face", Act::FaceHeight)
                .detail(format!("{at}"))
                .about("This face was made for other bones. Left and right move it down and up, 5 cm at most, until the eyes sit right.")
                .view(FACE),
        );
    }
    out
}

/// What there is to do with somebody: taking their face, their body or all of it, or playing as them.
fn person(now: &Now, who: u16) -> Vec<Entry> {
    let (model, name) = (people::model_of(who), NPCS[usize::from(who)].3);
    let mut out = Vec::new();
    if let (Some(own), true) = (now.lead.map(|l| NAMES[l]), now.is_self()) {
        let mark = |what: What| {
            let has = (now.guise.face == Some(model), now.guise.body == Some(model));
            let is_on = match what {
                What::Look => has == (true, true),
                What::Face => has.0,
                What::Body => has.1,
            };
            match now.guise.coming {
                Some(c) if c == (who, what) => Mark::Loading,
                _ if is_on => Mark::On,
                _ => Mark::None,
            }
        };
        let row = |icon, label: String, what: What, about: String| {
            let m = mark(what);
            Entry::action(icon, label, Act::Guise(who, what)).mark(m).detail(word(m)).about(clip(&about, TEXT_MAX))
        };
        // Whatever is made for a man doesn't fit a woman, except for the face.
        if now.guise.is_other {
            let (theirs, own_is) = if now.lead == Some(1) { ("a man's face", "her") } else { ("a woman's face", "his") };
            let about = format!("{own} gets {theirs} and keeps {own_is} own body, hair and clothes. The rest of them wouldn't fit.");
            out.push(row(icon::FACE, format!("Put their face on {own}"), What::Face, about).view(FACE));
        } else {
            let (his, he) = if now.lead == Some(1) { ("her", "she") } else { ("his", "he") };
            let look = format!("{own} looks like them, clothes too, and stays {own} in the story. From big people {he} only gets the face and hair.");
            out.push(row(icon::OUTFIT, format!("Make {own} look like them"), What::Look, look));
            out.push(row(icon::FACE, "Only their face".to_string(), What::Face, format!("{own} gets the face and keeps {his} own hair, body and clothes.")).view(FACE));
            out.push(row(icon::SHAPE, "Only their body".to_string(), What::Body, format!("{own} gets the body and keeps {his} own face and clothes.")));
        }
        let (all, at) = now.guise.looks;
        if all > 1 {
            out.push(
                Entry::new(Kind::Choice, icon::NEXT, "Which of their looks", Act::GuiseLook(who))
                    .detail(format!("{} of {all}", at % all + 1))
                    .about("The game has several versions of this person, often with another face. Choose one, then take it with a row above."),
            );
        }
        out.extend(own_again(now));
    } else {
        let own = now.lead.map_or("yourself", |l| NAMES[l]);
        out.push(
            Entry::action(icon::BACK, format!("Be {own} again"), Act::Yourself)
                .about(clip(&format!("Only {own} can take somebody's face or body, so turn back into {own} first."), TEXT_MAX)),
        );
    }
    let is_coming = now.coming == Some(model);
    let stays = if now.settings.keep_character { "You stay this person until you go back." } else { "You are this person until the game loads again." };
    out.push(
        Entry::action(icon::PLAY, "Play as them instead", Act::Become(who))
            .mark(if is_coming { Mark::Loading } else { Mark::None })
            .detail(if is_coming { "loading" } else { "" })
            .about(clip(&format!("Turns you into {name} altogether, with their voice and their way of moving. {stays}"), TEXT_MAX)),
    );
    out
}

fn tattoos(n: usize) -> String {
    if n == 1 { "1 tattoo".to_string() } else { format!("{n} tattoos") }
}

/// Whether all of these are worn, or on their way.
fn mark_of(now: &Now, all: &[u32]) -> Mark {
    let marks: Vec<Mark> = all.iter().map(|h| now.mark(*h, None)).collect();
    match marks.contains(&Mark::Loading) {
        _ if marks.is_empty() || marks.contains(&Mark::None) => Mark::None,
        true => Mark::Loading,
        false => Mark::On,
    }
}

/// The characters with tattoos, by the pages of the character list.
fn inked_sections(w: &Wardrobe, now: &Now) -> Vec<Entry> {
    let all: Vec<u16> = w.inked.iter().map(|p| p.who).collect();
    let is_on = |section| w.inked.iter().any(|p| NPCS[usize::from(p.who)].2 == section && p.looks.iter().any(|l| mark_of(now, l) == Mark::On));
    let row = |(i, n): (u8, usize)| {
        Entry::page(icons::of_section(i), SECTIONS[usize::from(i)].0, Screen::Ink(Some(i)))
            .detail(count(n))
            .on(is_on(i))
            .about("Everybody here who has tattoos. Type a name to search all of them at once.")
    };
    people::sections(&all).into_iter().map(row).collect()
}

/// A row for the tattoos of somebody.
fn inked_row(w: &Wardrobe, now: &Now, who: u16, label: String) -> Option<Entry> {
    let p = w.inked(who)?;
    let detail = match p.looks.len() {
        0 | 1 => tattoos(p.all.len()),
        n => format!("{n} looks, {}", tattoos(p.all.len())),
    };
    let e = Entry::page(icons::of_section(NPCS[usize::from(who)].2), label, Screen::InkOf(who));
    Some(e.detail(detail).on(p.looks.iter().any(|l| mark_of(now, l) == Mark::On)).about("Put on all of their tattoos, or only one of them."))
}

fn inked(w: &Wardrobe, now: &Now, section: Option<u8>, words: &[String]) -> Vec<Entry> {
    let all: Vec<u16> = w.inked.iter().map(|p| p.who).collect();
    let found = people::list(&all, section, words);
    if found.is_empty() {
        return vec![Entry::message(icon::INFO, "Nobody found").about("Try fewer letters. Some characters have no tattoos.")];
    }
    found.into_iter().filter_map(|i| inked_row(w, now, i, NPCS[usize::from(i)].3.to_string())).collect()
}

/// Whoever a search in everything names, for their tattoos.
fn inked_named(w: &Wardrobe, now: &Now, words: &[String]) -> Vec<Entry> {
    const MOST: usize = 3;
    let is_named = |who: u16| {
        let name = NPCS[usize::from(who)].3.to_lowercase();
        words.iter().all(|x| name.split(|c: char| !c.is_alphanumeric()).any(|part| x.chars().count() > 2 && part.starts_with(x.as_str())))
    };
    let named: Vec<u16> = w.inked.iter().map(|p| p.who).filter(|who| is_named(*who)).collect();
    // A word that many have in their names means something else.
    if named.len() > MOST {
        return Vec::new();
    }
    named.into_iter().filter_map(|i| inked_row(w, now, i, format!("{}'s tattoos", NPCS[usize::from(i)].3))).collect()
}

/// What somebody has on the skin: all at once, then each on its own.
fn tattoos_of(w: &Wardrobe, now: &Now, who: u16) -> Vec<Entry> {
    let Some(p) = w.inked(who) else { return vec![Entry::message(icon::INFO, "No tattoos")] };
    let view = |of: &[u32]| views::of_places(of.iter().filter_map(|h| w.find(*h)?.place));
    let look = |(i, l): (usize, &Vec<u32>)| {
        let label = if p.looks.len() == 1 { "All of their tattoos".to_string() } else { format!("All at once, look {}", i + 1) };
        let mark = mark_of(now, l);
        let detail = if mark == Mark::None { tattoos(l.len()) } else { word(mark).to_string() };
        let about = "Somebody else's set comes off for it. Single tattoos you added stay, up to one over the whole body.";
        Entry::action(icons::of_shelf(Shelf::Tattoos), label, Act::Ink(who, i as u16)).detail(detail).mark(mark).about(about).view(view(l))
    };
    let mut out: Vec<Entry> = p.looks.iter().enumerate().map(look).collect();
    out.extend(p.all.iter().take(MOST_ROWS).filter_map(|h| w.index_of(*h)).map(|i| piece(w, now, i, false)));
    let on: Vec<u32> = p.all.iter().copied().filter(|h| now.worn_in(*h).is_some()).collect();
    if !on.is_empty() {
        out.push(Entry::action(icon::OFF, "Take these tattoos off", Act::TakeOff(on.clone())).detail(count(on.len())).view(view(&on)));
    }
    out
}

fn settings(now: &Now) -> Vec<Entry> {
    let s = &now.settings;
    let layering = match s.layering {
        Mode::Smart | Mode::Stack if !now.adds => {
            "This version of the game keeps only one piece of each kind on. Different kinds still go over each other."
        }
        mode => mode.about(),
    };
    let switch = |icon, which, label, about| Entry::new(Kind::Switch(s.is_on(which)), icon, label, Act::Turn(which)).about(about);
    let choice = |icon, label, now: &str, about, act| Entry::new(Kind::Choice, icon, label, act).detail(now).about(about);
    let key = if hotkey::IS_OURS {
        Entry::page(icon::KEY, "Menu key", Screen::MenuKey).about("The key that opens this menu, for when another mod uses the same one.")
    } else {
        Entry::message(icon::KEY, "Menu key").about("VIper gives this menu its key. You can change it there, on the Key Bindings tab.")
    };
    vec![
        switch(
            Icon::Art("eye", 1),
            Switch::LivePreview,
            "Try on while scrolling",
            "Shows the highlighted piece on your character right away. Nothing is changed until you press Enter.",
        ),
        choice(
            Icon::Art("palette", 0),
            "Menu look",
            s.theme.name(),
            "Color is pink, violet and blue. Clear glass has no colors at all, and more of the game shows through.",
            Act::Look,
        ),
        choice(Icon::Art("stack", 3), "Menu size", s.size.name(), "Large is as high as the screen. Medium and small show more of the game.", Act::Size),
        Entry::new(Kind::Slider, Icon::Art("shades", 2), "Liquid Glass", Act::Glass)
            .detail(format!("{}", s.glass))
            .about("Left makes the glass clearer, right darker and easier to read. Enter puts it back in the middle."),
        switch(
            Icon::Art("sparkles", 2),
            Switch::MovingLight,
            "Moving background",
            "Big soft lights move slowly behind the glass of this menu.",
        ),
        choice(Icon::Art("speaker", 0), "Menu sounds", s.sounds.name(), "Short taps of real wood, glass and stone while you move through this menu.", Act::Sounds),
        choice(
            Icon::Art("controller", 6),
            "Buttons shown",
            s.buttons.name(),
            "Automatic shows the buttons of whatever you use: the keyboard, an Xbox controller or one for PlayStation.",
            Act::Buttons,
        ),
        switch(
            Icon::Art("camera", 5),
            Switch::Pictures,
            "Pictures on the icons",
            "Shows each piece on your character instead of its icon. The mod takes the pictures by itself while you scroll.",
        ),
        Entry::action(Icon::Art("camera", 8), "Take all pictures again", Act::DropPictures)
            .about("Deletes the pictures there are. New ones come while you scroll, or for a whole list with the last icon of it."),
        choice(Icon::Art("stack", 0), "Layering", s.layering.name(), layering, Act::Layering),
        choice(
            Icon::Art("people", 4),
            "Show clothes for",
            settings::group_name(s.clothes_of),
            settings::group_about(s.clothes_of),
            Act::ClothesOf,
        ),
        switch(
            Icon::Art("camcorder", 2),
            Switch::Camera,
            "Camera shows the body part",
            "Moves the camera to what you are choosing. Off leaves the game's own camera on.",
        ),
        switch(
            Icon::Art("movie", 3),
            Switch::SmoothCamera,
            "Smooth camera",
            "Moves the camera on every frame the game draws. Turn it off only if the picture flickers.",
        ),
        switch(
            Icon::Art("lock", 4),
            Switch::KeepCharacter,
            "Keep my character",
            "Whoever you turn into stays after loading, dying and starting the game again, until you go back.",
        ),
        switch(
            Icon::Art("coat", 3),
            Switch::CarryClothes,
            "Keep my clothes on when I switch",
            "What you wear stays on when you take a look or turn into somebody. Off gives you their clothes.",
        ),
        choice(Icon::Art("bookmark", 5), "Bring my clothes back", s.keep_clothes.name(), s.keep_clothes.about(), Act::KeepClothes),
        Entry::action(Icon::Art("sparkles", 7), "Keep what I wear now", Act::KeepNow)
            .about("Remembers all you have on, even what you bought in a shop or got from the story."),
        switch(
            Icon::Art("label", 1),
            Switch::OnlyMyFit,
            "Only what fits my character",
            "Hides clothes made for the other body. Jewelry, glasses, hats and bags show for both.",
        ),
        switch(
            Icon::Art("tooth", 4),
            Switch::ShowTeeth,
            "Show teeth while picking grills",
            "Your character opens the lips over closed teeth, like for a picture, so that you can see the grills.",
        ),
        key.detail(clip(&now.key, DETAIL_MAX)),
        Entry::action(icon::REPAIR, "Repair my look now", Act::Repair)
            .about("Loads all your clothes again and puts them on, for when something is missing or looks wrong."),
        Entry::message(icons::of_shelf(Shelf::Underwear), "Underwear always stays on")
            .about("Jason and Lucia never end up naked. To choose what they keep on, go to Underwear & swimwear."),
        Entry::action(icon::BACK, "Put everything back", Act::PutBack)
            .detail(if now.changed { "" } else { "nothing changed" })
            .about("Puts you back in what you wore before your first change."),
        Entry::action(Icon::Art("trash", 8), "Forget what is kept", Act::Forget)
            .detail(if now.remembers { "" } else { "nothing kept" })
            .about("Clothes and characters are not put back after loading any more. You stay as you are until then."),
        Entry::action(Icon::Art("floppy", 2), "Save the hash files", Act::Grab)
            .detail(now.saving.map_or_else(String::new, |n| format!("{n} of {}", dump::FILES)))
            .about("Reads all hashes from the game again and saves them as text files, one per category. A message says where."),
        Entry::message(Icon::Art("star", 7), format!("Leonida Fashion {}", env!("CARGO_PKG_VERSION")))
            .detail(format!("by {}", env!("CARGO_PKG_AUTHORS")))
            .about("Free and open source. Updates are on the mod's page and on GitHub: morechaoskev/leonida-fashion."),
    ]
}

fn menu_keys(now: &Now) -> Vec<Entry> {
    let row = |k: &'static str| {
        Entry::action(icon::KEY, k, Act::MenuKey(k)).on(now.key == k).about("Opens this menu from now on. Take one that no other mod uses.")
    };
    hotkey::KEYS.into_iter().map(row).collect()
}

/// The view of a whole page, for when it is empty.
pub fn view_of_page(screen: &Screen) -> View {
    match screen {
        Screen::SkinTones | Screen::Person(_) => FACE,
        Screen::Shape(Some(area)) => views::of_area(*area),
        _ => WHOLE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dress::LEADS;
    use crate::icons::tests::is_drawn;
    use crate::wardrobe::tests::{from_index, from_table};
    use viper::menu::{drawable, RowKind};

    fn man() -> Now {
        Now { female: Some(false), ..anybody() }
    }

    /// Nobody in particular: the menu shows everything.
    fn anybody() -> Now {
        Now {
            here: Rc::new((0..NPCS.len() as u16).collect()),
            model: Some(Model::from_hash(LEADS[0])),
            lead: Some(0),
            settings: Settings { clothes_of: Group::Big, ..Default::default() },
            body: Some(Ok(body::Seen { sliders: u64::MAX, ..Default::default() })),
            ..Default::default()
        }
    }

    fn wearing(items: &[(u32, u32)], now: Now) -> Now {
        let items = items.iter().map(|&(hash, variant)| Item { hash, variant }).collect();
        Now { worn: Worn { items, loading: Vec::new() }, ..now }
    }

    fn labels(all: &[Entry]) -> Vec<&str> {
        all.iter().map(|e| e.label.as_str()).collect()
    }

    /// The first piece in the menu that fits.
    fn piece_where(w: &Wardrobe, fits: impl Fn(&Piece) -> bool) -> u32 {
        w.pieces[..w.totals.listed].iter().position(fits).unwrap() as u32
    }

    fn check(e: &Entry) {
        assert!(e.label.chars().count() <= LABEL_MAX, "{}", e.label);
        assert!(e.detail.chars().count() <= DETAIL_MAX, "{}", e.detail);
        assert!(e.about.chars().count() <= TEXT_MAX, "{} ({})", e.about, e.about.chars().count());
        assert!(drawable(&e.label) && drawable(&e.detail) && drawable(&e.about), "{e:?}");
        assert!(is_drawn(e.icon), "{e:?}");
    }

    /// Opens every page below this one; how many there are.
    fn walk(w: &Wardrobe, now: &Now, screen: &Screen, listed: &mut usize) -> usize {
        let all = entries(w, now, screen, "");
        assert!(!all.is_empty(), "{screen:?} is empty");
        let mut pages = 1;
        for e in &all {
            check(e);
            match &e.act {
                Act::Open(to) => {
                    assert_eq!(e.row().kind, RowKind::Submenu);
                    let to = target(w, now, *to);
                    assert_ne!(&to, screen, "{} leads nowhere", e.label);
                    // The lists of everything are only looked at once, further down.
                    if !e.label.starts_with("Everything ") && !matches!(to, Screen::Outfits | Screen::Tab(_)) {
                        pages += walk(w, now, &to, listed);
                    }
                }
                // The tattoos of somebody are in the categories as well.
                Act::Piece(_) if !matches!(screen, Screen::SkinTones | Screen::InkOf(_)) => *listed += 1,
                _ => {}
            }
        }
        pages
    }

    #[test]
    fn saved_outfits_open_and_go_by_their_names() {
        let w = from_table();
        let outfit = |n, title: &str, is_on| Outline { n, title: title.to_string(), is_named: !title.starts_with("Outfit"), pieces: 9, is_on };
        let longest = "W".repeat(keeper::NAME_MAX);
        let now = Now { saved: vec![outfit(1, "Outfit 1", true), outfit(4, "Beach day", false), outfit(24, &longest, false)], ..man() };
        assert_eq!(walk(&w, &now, &Screen::Saved, &mut 0), 7);
        let list = entries(&w, &now, &Screen::Saved, "");
        assert_eq!(labels(&list), ["Save what I wear now", "Put these in the game's wardrobe", "Outfit 1", "Beach day", longest.as_str()]);
        assert_eq!(list[2].mark, Mark::On);
        let other = Now { model: Some(Model::from_hash(1)), ..now.clone() };
        assert!(entries(&w, &other, &Screen::Saved, "").iter().all(|e| e.act != Act::Own), "only a main character has a wardrobe");
        // The clothes alone, with your own hair and tattoos, is a row of its own.
        let one = entries(&w, &now, &Screen::SavedOne(4), "");
        assert!(one.iter().any(|e| e.act == Act::LoadOutfit(4, Part::Clothes)) && one.iter().any(|e| e.act == Act::LoadOutfit(4, Part::All)));
        let named = |n, typed: &str| entries(&w, &now, &Screen::Rename(n), typed);
        assert_eq!(labels(&named(1, "")), ["Type a name"]);
        assert_eq!(labels(&named(1, "Date night ")), ["Call it Date night"]);
        assert_eq!(labels(&named(4, "")), ["Call it Outfit 4 again"]);
        check(&named(1, &"m".repeat(80))[0]);
        for gone in [Screen::SavedOne(2), Screen::Rename(2)] {
            assert_eq!(labels(&entries(&w, &now, &gone, "")), ["This outfit was deleted"]);
        }
    }

    #[test]
    fn the_menu_key_is_marked() {
        let now = Now { key: "F7".to_string(), ..man() };
        let all = entries(&from_table(), &now, &Screen::MenuKey, "");
        all.iter().for_each(check);
        assert_eq!(all.iter().filter(|e| e.mark == Mark::On).map(|e| e.label.as_str()).collect::<Vec<_>>(), ["F7"]);
    }

    #[test]
    fn every_page_opens_and_every_text_fits() {
        let w = from_table();
        let all = |now: &Now| {
            let mut listed = 0;
            let sections = Tab::ALL.iter().filter(|t| **t != Tab::Brands);
            let pages: usize = sections.map(|t| walk(w, now, &Screen::Tab(*t), &mut listed)).sum();
            let mut of_brands = 0;
            assert!(walk(w, now, &Screen::Tab(Tab::Brands), &mut of_brands) > BRANDS.len() / 2);
            assert_eq!(of_brands, w.brands(now.limit()).iter().map(|m| m.rows).sum::<usize>());
            assert!(pages > 200, "{pages}");
            listed
        };
        // Every piece of the wardrobe is on exactly one of them, all colors of a design in one row.
        assert_eq!(all(&anybody()), w.list(w.all(), &[], Filter::NONE, 0, Limit::NONE).1);
        for (female, upto) in [(false, Group::Npc), (true, Group::Own)] {
            let settings = Settings { clothes_of: upto, ..Default::default() };
            let now = Now { female: Some(female), plain: female, settings, ..anybody() };
            assert_eq!(all(&now), w.list(w.all(), &[], Filter::NONE, 0, now.limit()).1);
        }
    }

    #[test]
    fn the_sections_share_the_categories() {
        let w = from_index();
        let first = |tab| entries(w, &man(), &Screen::Tab(tab), "");
        let clothes = first(Tab::Wardrobe);
        assert_eq!(labels(&clothes)[..3], ["Wearing now", "My outfits", "Tops"]);
        assert_eq!(clothes.last().unwrap().label, "Complete outfits");
        assert!(clothes[2].about.starts_with("T-shirts, shirts, tank tops"), "{}", clothes[2].about);
        assert_eq!((clothes[2].icon, clothes[2].view.name), (Icon::Art("tee", 0), "Upper body"));
        let body = first(Tab::Body);
        assert_eq!(labels(&body), ["Body shape", "Skin tone", "Hair", "Beards, brows & lashes", "Tattoos", "Makeup", "Nails"]);
        assert_eq!(clothes.len() - 3 + body.len() - 2, Shelf::ALL.len());
        // Without the mod's own screen there are no tabs, so the sections are rows.
        let plain = entries(w, &Now { plain: true, ..man() }, &Screen::Tab(Tab::Wardrobe), "");
        assert_eq!(labels(&plain)[plain.len() - 4..], ["Brands", "Characters", "Skin & body", "Settings"]);
    }

    #[test]
    fn brands_have_pages() {
        let w = from_table();
        let page = |b| target(w, &man(), Screen::Brand(b));
        let of = |name: &str| BRANDS.iter().position(|b| b.0 == name).unwrap() as u8;
        let home = entries(w, &man(), &Screen::Tab(Tab::Brands), "");
        assert_eq!((home[0].label.as_str(), home[0].icon), ("Eris", Icon::Brand(0)));
        assert!(home[0].detail.starts_with("like Nike \u{B7} ") && home[0].about.contains("T-shirts"), "{:?}", home[0]);
        // A brand that makes a lot has its kinds, one with little only a list.
        assert_eq!(
            (page(of("Eris")), page(of("Novak Laurent"))),
            (Screen::Brand(0), Screen::List(w.all(), Filter::of_brand(of("Novak Laurent"))))
        );
        let eris = entries(w, &man(), &page(0), "");
        assert_eq!(eris[0].label, "Everything by Eris");
        assert!(eris.len() > 5 && eris[1..].iter().all(|e| matches!(e.act, Act::Open(Screen::List(_, Filter { brand: Some(0), .. })))));
        // The search knows the brands by both names, and what they make.
        for text in ["nike", "eris"] {
            let found = entries(w, &man(), &Screen::Tab(Tab::Brands), text);
            assert_eq!(found[0].act, Act::Open(Screen::Brand(0)));
            assert!(found.len() > 50 && found[1..50].iter().all(|e| matches!(e.icon, Icon::Brand(0) | Icon::Piece(.., Some(0)))), "{text}");
        }
        let found = entries(w, &man(), &Screen::Brand(0), "socks");
        assert!(!found.is_empty() && found.iter().all(|e| e.piece().is_some_and(|i| w.pieces[i as usize].brand == Some(0))));

        // Only what is worn of it comes off here.
        let of_brand = |b: Option<u8>| piece_where(w, |p| p.brand == b && p.who.suits(Some(false)) && p.group == Group::Own);
        let worn = [of_brand(Some(0)), of_brand(None)].map(|i| (w.pieces[i as usize].hash, w.pieces[i as usize].variants[0]));
        let now = wearing(&worn, man());
        for screen in [Screen::Brand(0), Screen::List(w.all(), Filter::of_brand(0))] {
            assert_eq!(entries(w, &now, &screen, "").pop().unwrap().act, Act::TakeOff(vec![worn[0].0]));
        }
        assert_eq!(entries(w, &now, &Screen::Tab(Tab::Brands), "").iter().filter(|e| e.mark == Mark::On).count(), 1);
    }

    #[test]
    fn tattoos_are_found_by_who_has_them() {
        let w = from_index();
        let tattoos = w.branches(w.all(), Limit::NONE).into_iter().find(|b| b.label == Shelf::Tattoos.name()).unwrap().spot;
        let page = entries(w, &man(), &Screen::Place(tattoos), "");
        assert_eq!((page[1].label.as_str(), &page[1].act), ("By character", &Act::Open(Screen::Ink(None))));
        // Every section leads to people, and everybody to tattoos.
        let sections = entries(w, &man(), &Screen::Ink(None), "");
        assert_eq!(sections[0].label, "Story characters");
        let mut people = 0;
        for s in &sections {
            check(s);
            let Act::Open(screen) = &s.act else { panic!() };
            for e in entries(w, &man(), screen, "") {
                check(&e);
                let Act::Open(Screen::InkOf(who)) = e.act else { panic!() };
                let rows = entries(w, &man(), &Screen::InkOf(who), "");
                rows.iter().for_each(check);
                assert!(rows.iter().any(|r| matches!(r.act, Act::Ink(..) | Act::Piece(_))), "{}", e.label);
                people += 1;
            }
        }
        assert_eq!(people, w.inked.len());

        // Dwnply is found by name, on this page and from anywhere.
        let found = entries(w, &man(), &Screen::Ink(None), "dwnply");
        let Act::Open(Screen::InkOf(who)) = found[0].act else { panic!() };
        assert_eq!((found.len(), found[0].label.as_str()), (1, "Dwnply"));
        assert_eq!(entries(w, &man(), &Screen::Tab(Tab::Body), "dwnply")[0].act, Act::Open(Screen::InkOf(who)));
        assert!(!entries(w, &man(), &Screen::Tab(Tab::Body), "black").iter().any(|e| matches!(e.act, Act::Open(_))));
        let his = entries(w, &man(), &Screen::InkOf(who), "");
        assert_eq!((his[0].label.as_str(), &his[0].act, his.len()), ("All of their tattoos", &Act::Ink(who, 0), 2));

        // With them on, the page says so and takes them off.
        let hash = w.inked(who).unwrap().all[0];
        let now = wearing(&[(hash, w.find(hash).unwrap().variants[0])], man());
        let his = entries(w, &now, &Screen::InkOf(who), "");
        assert_eq!((his[0].mark, his.last().unwrap().act.clone()), (Mark::On, Act::TakeOff(vec![hash])));
        assert_eq!(entries(w, &now, &Screen::Ink(None), "").iter().filter(|e| e.mark == Mark::On).count(), 1);
    }

    #[test]
    fn what_is_worn_is_marked_and_comes_off() {
        let w = from_index();
        let is_alone = |i: &u32| w.colors(*i).len() == 1;
        let i = (0..w.totals.listed as u32).filter(|i| w.pieces[*i as usize].variants.len() > 1).find(is_alone).unwrap();
        let p = &w.pieces[i as usize];
        let now = wearing(&[(p.hash, p.variants[1])], anybody());
        let home = entries(w, &now, &Screen::Tab(Tab::Wardrobe), "");
        let marked: Vec<&str> = home.iter().filter(|e| e.mark == Mark::On).map(|e| e.label.as_str()).collect();
        assert_eq!(marked, [p.shelf().unwrap().name()]);

        let hash = format!("{:08x}", p.hash);
        let found = entries(w, &now, &Screen::Tab(Tab::Body), &hash);
        assert_eq!((found[0].detail.as_str(), &found[0].act), ("on", &Act::Piece(i)));
        let styles = entries(w, &now, &Screen::Styles(i), "");
        assert_eq!(styles.len(), p.variants.len() + 1);
        assert!(styles[0].mark == Mark::None && styles[1].mark == Mark::On);
        assert_eq!(styles.last().unwrap().act, Act::TakeOff(vec![p.hash]));
        let on = entries(w, &now, &Screen::Worn, "");
        assert_eq!((on.len(), &on[0].act, on[0].detail.as_str()), (1, &Act::Piece(i), p.shelf().unwrap().title()));

        // While it loads, it says so.
        let loading = Now { worn: Worn { loading: now.worn.items.clone(), ..now.worn.clone() }, ..now.clone() };
        assert_eq!(entries(w, &loading, &Screen::Tab(Tab::Wardrobe), &hash)[0].detail, "loading");
    }

    #[test]
    fn a_list_ends_with_what_to_take_off() {
        let w = from_index();
        let p = &w.pieces[0];
        let now = wearing(&[(p.hash, p.variants[0])], anybody());
        let (tops, _) = w.descend(w.branches(w.all(), Limit::NONE)[0].spot, Limit::NONE);
        let last = |now: &Now| entries(w, now, &Screen::List(tops, Filter::NONE), "").pop().unwrap();
        assert_eq!(last(&now).act, Act::TakeOff(vec![p.hash]));
        // There are more pieces than one page has room for.
        let all = w.list(w.all(), &[], Filter::NONE, 0, Limit::NONE).1;
        let everything = entries(w, &anybody(), &Screen::List(w.all(), Filter::NONE), "");
        assert_eq!(everything.last().unwrap().label, format!("{} more", count(all - MOST_ROWS)));
    }

    #[test]
    fn a_search_says_when_there_is_nothing() {
        let w = from_index();
        let home = Screen::Tab(Tab::Wardrobe);
        let i = piece_where(w, |p| !p.who.suits(Some(false)));
        let hash = format!("0x{:08X}", w.pieces[i as usize].hash);
        assert_eq!(labels(&entries(w, &man(), &home, &hash)), ["Nothing for your character"]);
        assert_eq!(entries(w, &anybody(), &home, &hash)[0].act, Act::Piece(i));
        for screen in [home, Screen::Outfits] {
            assert_eq!(labels(&entries(w, &man(), &screen, "nosuchword")), ["Nothing found"]);
        }
        assert_eq!(labels(&entries(w, &man(), &Screen::Tab(Tab::Characters), "nosuchword")), ["Nobody found"]);
    }

    #[test]
    fn skin_tones_can_be_taken_off() {
        let w = from_index();
        let all = entries(w, &anybody(), &Screen::SkinTones, "");
        assert_eq!((all.len(), all[0].mark, all[13].label.as_str()), (14, Mark::On, "Skin tone 13"));
        let Act::Piece(i) = all[3].act else { panic!() };
        let hash = w.pieces[i as usize].hash;
        let now = wearing(&[(hash, 0)], anybody());
        let all = entries(w, &now, &Screen::SkinTones, "");
        assert_eq!((all[0].mark, all[3].mark, &all[0].act), (Mark::None, Mark::On, &Act::TakeOff(vec![hash])));
        assert_eq!(entries(w, &now, &Screen::Tab(Tab::Body), "")[1].detail, "3 of 13");
    }

    #[test]
    fn a_body_has_only_the_sliders_that_do_something() {
        let of = |sliders: u64| {
            let now = Now { body: Some(Ok(body::Seen { sliders, ..Default::default() })), ..man() };
            let first = shape(&now);
            let all: usize = Area::ALL.iter().map(|a| shape_of(&now, *a).iter().filter(|e| e.kind == Kind::Slider).count()).sum();
            (first.iter().filter(|e| e.kind == Kind::Page).count(), first.iter().filter(|e| e.kind == Kind::Slider).count(), all)
        };
        assert_eq!((of(u64::MAX), of(0b1), of(0)), ((6, 2, 36), (1, 2, 1), (0, 2, 0)));
        for body in [None, Some(Err("Not here."))] {
            let all = shape(&Now { body, ..man() });
            assert_eq!((all.len(), all[0].kind, &all[0].act), (1, Kind::Message, &Act::Nothing));
        }
        let e = &shape(&man())[1];
        assert_eq!((e.label.as_str(), e.detail.as_str(), &e.act), ("Weight", "0", &Act::Slide(body::WEIGHT)));
    }

    #[test]
    fn the_characters_say_who_you_are() {
        let w = from_index();
        let page = Screen::Tab(Tab::Characters);
        let first = &entries(w, &man(), &page, "")[0];
        assert_eq!((first.label.as_str(), &first.act), ("You are Jason", &Act::Nothing));

        let who = NPCS.iter().position(|n| n.3 == "Raul").unwrap() as u16;
        let now = Now { model: Some(people::model_of(who)), outfits: (4, 1), is_kept: true, ..man() };
        let all = entries(w, &now, &page, "");
        assert_eq!((all[0].label.as_str(), &all[0].act), ("Be Jason again", &Act::Yourself));
        assert_eq!((all[1].label.as_str(), all[1].detail.as_str()), ("Their next outfit", "2 of 4"));
        let found = entries(w, &now, &page, "raul");
        assert_eq!((found[0].detail.as_str(), &found[0].act), ("you", &Act::Become(who)));
        let found: Vec<Entry> = found.into_iter().chain(entries(w, &man(), &page, "raul")).collect();
        assert!(found.iter().any(|e| e.act == Act::Open(Screen::Person(who))));
        for e in all.iter().chain(&found) {
            check(e);
        }
        // Who can't be told apart can still go back.
        let lost = Now { lead: None, ..now };
        assert_eq!(entries(w, &lost, &page, "")[0].label, "Be yourself again");
    }

    #[test]
    fn a_face_and_a_body_can_be_taken_and_given_back() {
        let w = from_index();
        let find = |name: &str| NPCS.iter().position(|n| n.3 == name).unwrap() as u16;
        let who = find("Raul");
        let acts = |all: &[Entry]| all.iter().map(|e| e.act.clone()).collect::<Vec<_>>();
        let take = [What::Look, What::Face, What::Body].map(|x| Act::Guise(who, x));

        let me = Now { guise: guise::Seen { looks: (5, 1), ..Default::default() }, ..man() };
        let all = entries(w, &me, &Screen::Person(who), "");
        assert_eq!(acts(&all), [&take[..], &[Act::GuiseLook(who), Act::Become(who)]].concat());
        assert_eq!((all[0].label.as_str(), all[3].detail.as_str(), all[3].kind), ("Make Jason look like them", "2 of 5", Kind::Choice));

        // One look is nothing to choose from; what is on is marked and can be given back.
        let theirs = Some(people::model_of(who));
        let has = |face, body, coming| Now { guise: guise::Seen { face, body, coming, looks: (1, 0), ..Default::default() }, ..man() };
        let on = has(theirs, None, None);
        let face = entries(w, &on, &Screen::Person(who), "");
        assert_eq!(acts(&face), [&take[..], &[Act::OwnLook(What::Face), Act::Become(who)]].concat());
        assert_eq!((face[0].mark, face[1].mark, face[2].mark), (Mark::None, Mark::On, Mark::None));
        let both = has(theirs, theirs, None);
        let whole = entries(w, &both, &Screen::Person(who), "");
        assert_eq!(acts(&whole)[3..6], [What::Look, What::Face, What::Body].map(Act::OwnLook));
        assert_eq!(whole[0].mark, Mark::On);
        let coming = has(None, None, Some((who, What::Body)));
        assert_eq!(entries(w, &coming, &Screen::Person(who), "")[2].mark, Mark::Loading);

        // Between a man and a woman only the face is there to take.
        let she = Now { model: Some(Model::from_hash(LEADS[1])), lead: Some(1), guise: guise::Seen { looks: (3, 0), is_other: true, ..Default::default() }, ..man() };
        let hers = entries(w, &she, &Screen::Person(who), "");
        assert_eq!(acts(&hers), [Act::Guise(who, What::Face), Act::GuiseLook(who), Act::Become(who)]);
        assert_eq!(hers[0].label, "Put their face on Lucia");

        // His face on her can go up and down, on both pages.
        let on_her = Now { guise: guise::Seen { face: theirs, height: Some(-20), ..she.guise.clone() }, ..she.clone() };
        let moved = entries(w, &on_her, &Screen::Person(who), "");
        let slider = moved.iter().find(|e| e.act == Act::FaceHeight).unwrap();
        assert_eq!((slider.kind, slider.detail.as_str(), slider.view), (Kind::Slider, "-20", FACE));
        assert!(entries(w, &on_her, &Screen::Tab(Tab::Characters), "").iter().any(|e| e.act == Act::FaceHeight));
        assert!(!face.iter().any(|e| e.act == Act::FaceHeight));

        // The first page has the way back too, and the list says who it is.
        let first = entries(w, &both, &Screen::Tab(Tab::Characters), "");
        assert_eq!(acts(&first)[1..4], [What::Look, What::Face, What::Body].map(Act::OwnLook));
        let row = |now: &Now| entries(w, now, &Screen::Tab(Tab::Characters), "raul").into_iter().find(|e| e.act == Act::Open(Screen::Person(who))).unwrap();
        assert_eq!((row(&on).detail, row(&both).detail, row(&coming).detail), ("their face".into(), "face and body".into(), "loading".into()));

        // As somebody else there is no main character to give a face to.
        let other = Now { model: Some(people::model_of(find("Lucia Dad"))), ..me.clone() };
        assert_eq!(acts(&entries(w, &other, &Screen::Person(who), "")), [Act::Yourself, Act::Become(who)]);
        // The main characters are only somebody to be, and so are animals.
        assert!(!has_page(&me, find("Lucia")) && !has_page(&me, find("Jason")));
        let animal = NPCS.iter().position(|n| SECTIONS[usize::from(n.2)].1).unwrap() as u16;
        assert!(!has_page(&me, animal));

        for e in all.iter().chain(&face).chain(&whole).chain(&first).chain(&hers).chain(&moved) {
            check(e);
        }
        // Everybody's name fits.
        for i in (0..NPCS.len() as u16).filter(|i| has_page(&me, *i)) {
            entries(w, &me, &Screen::Person(i), "").iter().for_each(check);
        }
    }

    #[test]
    fn contents_read_as_a_sentence() {
        assert_eq!(contents(&["T-shirts", "Shirts", "SWAT", "T-shirts"]), "T-shirts, shirts, SWAT, T-shirts.");
        assert!(contents(&["Something"; 40]).ends_with(" and more."));
        assert!(contents(&["Something"; 40]).chars().count() <= TEXT_MAX);
    }
}
