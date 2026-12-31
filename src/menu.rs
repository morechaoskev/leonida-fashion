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
use crate::inputs::{Device, Inputs, Moves, BUTTON_R3, BUTTON_X, BUTTON_Y};
use crate::keeper::Saved;
use crate::layers::Mode;
use crate::names::{capital, clip};
use crate::notice;
use crate::npcs::{NPCS, SECTIONS};
use crate::pages::{self, Act, Entry, Now, Outline, Screen, Tab};
use crate::panel::{self, Card, Head, Kind, Line, List, Mark, Shown, State, Tone, CELLS, COLUMNS, LETTERS, ROWS};
use crate::people;
use crate::photos::{self, Key, Next, Row as Pose, Run, Taken};
use crate::search;
use crate::settings::{self, Buttons, Keep, Size, Switch, Theme};
use crate::smooth;
use crate::shelves::Shelf;
use crate::sounds::{self, Set, Sound};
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
    /// Icons side by side instead of rows.
    icons: bool,
    /// Opened to type a search: its field waits for letters.
    seeks: bool,
    /// The first row on the screen.
    top: usize,
}

/// Whether a page has icons side by side, like a phone. Whatever is turned or read stays in rows.
fn has_icons(screen: &Screen, entries: &[Entry]) -> bool {
    let is_list = matches!(
        screen,
        Screen::Tab(Tab::Settings) | Screen::MenuKey | Screen::Shape(_) | Screen::Person(_) | Screen::SavedOne(_) | Screen::Rename(_) | Screen::Failed(_)
    );
    !is_list && entries.iter().any(|e| e.kind != Kind::Message)
}

/// The letters for typing with a controller, as `Board` in `ui/Pad.hx` has them: `<` erases and `_` is the space,
/// as wide as three.
const BOARD: [&str; 4] = ["1234567890", "QWERTYUIOP", "ASDFGHJKL<", "ZXCVBNM_"];
const ERASE: usize = 2 * LETTERS + 9;
const SPACE: usize = 3 * LETTERS + 7;
/// The letter in the middle: all others are as near as they can be.
const FIRST_LETTER: usize = 2 * LETTERS + 4;
/// How many rows VIper's page has at least while the letters are there: with fewer it doesn't say which way the
/// player went.
const BOARD_ROWS: usize = 24;

/// What a place on the board types.
fn letter(at: usize) -> char {
    BOARD.get(at / LETTERS).and_then(|row| row.chars().nth(at % LETTERS)).unwrap_or('_')
}

/// The place on the board that way from `at`, around the edges.
fn on_board(at: usize, way: Way) -> usize {
    let (row, col) = (at / LETTERS, at % LETTERS);
    let to = match way {
        Way::Up => (row + BOARD.len() - 1) % BOARD.len() * LETTERS + col,
        Way::Down => (row + 1) % BOARD.len() * LETTERS + col,
        Way::Left if at == SPACE => at - 1,
        Way::Left => row * LETTERS + (col + LETTERS - 1) % LETTERS,
        Way::Right if at == SPACE => row * LETTERS,
        Way::Right => row * LETTERS + (col + 1) % LETTERS,
        Way::PageUp | Way::PageDown => at,
    };
    to.min(SPACE)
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
    /// The page the letters for typing with a controller are on, and which one is chosen.
    board: Option<(u32, usize)>,
    /// How many steps the selection made.
    steps: usize,
    /// What the camera shows, and what the player wants to see instead of the highlighted part.
    view: Option<View>,
    own_view: Option<View>,
    camera_at: u64,
    is_calm: bool,
    calm_at: u64,
    /// What is ready for a photo, and since when.
    ready: Option<(Key, u64)>,
    /// All photos of a list are being taken.
    run: Option<Run>,
    /// Another window was in front when the last one was taken.
    is_away: bool,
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

/// Where the player went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
}

/// Which key brought VIper's menu from one of its `count` rows to another: it only says where it is now. `paging`:
/// one of the page keys is down.
fn way(from: usize, to: usize, count: usize, paging: bool) -> Way {
    let last = count.saturating_sub(1);
    match to {
        // A page key at the end of the list goes nowhere.
        _ if to == from => if from == 0 { Way::PageUp } else { Way::PageDown },
        _ if paging => if to > from { Way::PageDown } else { Way::PageUp },
        _ if to == from + 1 || (from == last && to == 0) => Way::Down,
        _ if to + 1 == from || (from == 0 && to == last) => Way::Up,
        _ if to > from => Way::PageDown,
        _ => Way::PageUp,
    }
}

/// Where that leads among icons side by side, `cells` of them on the screen.
fn moved(from: usize, way: Way, count: usize, cells: usize) -> usize {
    let last = count.saturating_sub(1);
    match way {
        Way::Left if from == 0 => last,
        Way::Left => from - 1,
        Way::Right if from >= last => 0,
        Way::Right => from + 1,
        Way::Down if from + COLUMNS <= last => from + COLUMNS,
        Way::Down if from / COLUMNS < last / COLUMNS => last,
        Way::Down => from % COLUMNS,
        Way::Up if from >= COLUMNS => from - COLUMNS,
        Way::Up => (last / COLUMNS * COLUMNS + from % COLUMNS).min(last),
        Way::PageDown => (from + cells).min(last),
        Way::PageUp => from.saturating_sub(cells),
    }
}

/// Which row is the first on the screen, so that the highlighted one and its neighbors are there.
fn window(top: usize, selected: usize, count: usize, rows: usize) -> usize {
    top.max((selected + 2).saturating_sub(rows)).min(selected.saturating_sub(1)).min(count.saturating_sub(rows))
}

/// How many icons are on the screen. The letters take the place of half of them.
const fn cells(board: bool) -> usize {
    if board { CELLS / 2 } else { CELLS }
}

/// Where the page keys lead to when `rows` are on the screen. VIper's menu went to `to`: it jumps by as many as
/// its own list shows, and with fewer on the screen nobody would see some of them.
fn paged(from: usize, to: usize, count: usize, rows: usize) -> usize {
    let last = count.saturating_sub(1);
    // Up from the first row leads to the last one, and the other way around.
    let is_round = (from == 0 && to == last) || (from == last && to == 0);
    if is_round || from.abs_diff(to) <= rows {
        to
    } else if to > from {
        from + rows
    } else {
        from - rows
    }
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

/// What a row that isn't a piece has more or less of, or several of; "" if there is nothing to turn.
fn side_word(act: &Act) -> &'static str {
    match act {
        Act::Tint => "color",
        Act::GuiseLook(_) => "look",
        Act::Slide(_) | Act::Glass => "less, more",
        Act::FaceHeight => "lower, higher",
        Act::BodyType | Act::Turn(_) | Act::Look | Act::Size | Act::Sounds | Act::Buttons | Act::ClothesOf | Act::Layering | Act::KeepClothes => "change",
        _ => "",
    }
}

/// The names of the buttons.
#[derive(Clone, Copy)]
struct Names {
    /// Buttons of a controller, and those of a PlayStation.
    pad: bool,
    sony: bool,
}

impl Names {
    /// Those of what the player uses, unless they chose others.
    fn of(chosen: Buttons, used: Device) -> Names {
        let (pad, sony) = match (chosen, used) {
            (Buttons::Keyboard, _) | (Buttons::Automatic, Device::Keyboard) => (false, false),
            (Buttons::Xbox, _) | (Buttons::Automatic, Device::Xbox) => (true, false),
            (Buttons::PlayStation, _) | (Buttons::Automatic, Device::PlayStation) => (true, true),
        };
        Names { pad, sony }
    }

    /// A button as the movie draws it, or two of them: `ui/Pad.hx` has their names.
    fn button(self, names: &str) -> String {
        let sign = if self.sony { "~p" } else { "~x" };
        names.split(' ').map(|n| format!("{sign}{n}")).collect::<Vec<_>>().join(" ")
    }

    fn pick(self, key: &str, button: &str) -> String {
        if self.pad { self.button(button) } else { key.to_string() }
    }

    /// What opens and closes the menu.
    fn menu_key(self, key: &str) -> String {
        match (self.pad, self.sony) {
            (false, _) => key.to_string(),
            (_, false) => "View + \u{2193}".to_string(),
            (_, true) => "Create + \u{2193}".to_string(),
        }
    }

    /// How the camera is moved.
    const fn camera(self) -> &'static str {
        if self.pad {
            "Right stick turns and zooms.\nR3 shows the next part."
        } else {
            "Numpad 7/9 or [ ] turns, Home/End zooms.\nTab shows the next part, Insert the other side."
        }
    }
}

/// What the keys under the list work on.
struct Keys<'a> {
    names: Names,
    icons: bool,
    /// The first page of a section, or something was typed that can be erased.
    is_first: bool,
    typed: bool,
    light: Option<&'a Entry>,
    /// What there is to turn on the highlighted row, and whether what it shows is worn.
    word: &'a str,
    is_on: bool,
    /// Whether there is something to take off, and a camera to move.
    off: bool,
    camera: bool,
    /// The letters are there.
    board: bool,
}

/// The keys under the list, in two lines.
fn keys(k: &Keys<'_>) -> String {
    let (n, mut first, mut second) = (k.names, Vec::new(), Vec::new());
    let line = |keys: Vec<(String, &str)>| keys.into_iter().map(|(k, what)| format!("{k}\t{what}")).collect::<Vec<_>>().join("\t");
    if k.board {
        first.extend([(n.button("D"), "Letters"), (n.button("A"), "Type"), (n.button("B"), "Done")]);
        second.extend([(n.button("X"), "Erase"), (n.button("Y"), "Space")]);
        return [line(first), line(second)].join("\n");
    }
    let word = capital(k.word);
    first.push((n.pick(if k.icons { "\u{2190} \u{2191} \u{2193} \u{2192}" } else { "\u{2191} \u{2193}" }, "D"), "Browse"));
    if !word.is_empty() && !k.icons && !n.pad {
        first.push(("\u{2190} \u{2192}".to_string(), &word));
    }
    let enter = k.light.map_or("", |e| match &e.act {
        Act::Nothing => "",
        Act::Open(_) => "Open",
        Act::Piece(_) | Act::Ink(..) if k.is_on => "Take off",
        Act::Piece(_) | Act::Style(..) | Act::Outfit(_) | Act::LoadOutfit(..) => "Put it on",
        Act::Ink(..) => "Put them on",
        Act::TakeOff(_) => "Take off",
        Act::Become(_) => "Become",
        Act::Guise(..) => "Take it",
        Act::OwnLook(_) => "Give it back",
        Act::Turn(_) => "Switch",
        Act::MenuKey(_) => "Use this key",
        Act::Tint => "Next color",
        Act::BodyType | Act::GuiseLook(_) | Act::Look | Act::Size | Act::Sounds | Act::Buttons | Act::Layering | Act::ClothesOf | Act::KeepClothes => "Next",
        Act::Slide(_) | Act::FaceHeight | Act::Glass => "Middle",
        Act::Shoot => "Take them",
        _ => "Do it",
    });
    if !enter.is_empty() {
        first.push((n.pick("Enter", "A"), enter));
    }
    let back = if k.typed && !n.pad {
        "Erase"
    } else if k.is_first {
        "Close"
    } else {
        "Back"
    };
    first.push((n.pick("Backspace", "B"), back));
    if !word.is_empty() && k.icons {
        second.push((n.pick("Shift \u{2190} \u{2192}", "LT RT"), word.as_str()));
    } else {
        second.push((n.pick("Ctrl \u{2190} \u{2192}", "LB RB"), "Tabs"));
    }
    if k.camera {
        second.push(if n.pad { (n.button("R3"), "Next part") } else { ("Tab".to_string(), "Next body part") });
    }
    if k.off {
        second.push((n.pick("Delete", "X"), "Take off"));
    }
    [line(first), line(second)].join("\n")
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
            board: None,
            steps: 0,
            view: None,
            own_view: None,
            camera_at: 0,
            is_calm: false,
            calm_at: 0,
            ready: None,
            run: None,
            is_away: false,
            work: Work::default(),
        }
    }

    // --- Pages ----------------------------------------------------------------------------------

    /// Makes a page and remembers it as open.
    fn page(&mut self, screen: Screen, title: &str) -> Page {
        self.page_with(screen, title, String::new(), false)
    }

    /// The same with what was typed on it.
    fn page_with(&mut self, screen: Screen, title: &str, search: String, seeks: bool) -> Page {
        let id = self.next_id;
        self.next_id += 1;
        let entries = pages::entries(&self.app.wardrobe(), &self.now, &screen, &search);
        self.open.push(Open {
            id,
            screen,
            title: title.to_string(),
            search,
            version: self.version,
            plain: self.now.plain,
            icons: has_icons(&screen, &entries),
            entries,
            seeks,
            top: 0,
        });
        self.made(self.open.len() - 1)
    }

    /// An open page as VIper wants it.
    fn made(&self, at: usize) -> Page {
        let o = &self.open[at];
        // VIper's menu shows the mod's name above the first page.
        let title = if at == 0 && o.screen == Screen::Tab(Tab::Wardrobe) { TITLE } else { &o.title };
        let mut page = Page::new(o.id, title, self.rows_of(o));
        if pages::hint(&o.screen).is_some() {
            page.search = Some(o.search.clone());
        }
        if o.plain {
            page
        } else {
            page.drawn_by_mod()
        }
    }

    /// The rows of a page for VIper; see [`BOARD_ROWS`].
    fn rows_of(&self, o: &Open) -> Vec<Row> {
        let mut rows: Vec<Row> = o.entries.iter().map(Entry::row).collect();
        if self.board.is_some_and(|b| b.0 == o.id) && rows.len() < BOARD_ROWS {
            rows.resize_with(BOARD_ROWS, || Row::action(""));
        }
        rows
    }

    /// Goes to the first page of a section.
    fn show_tab(&mut self, menu: &mut Menu, tab: Tab) {
        self.open.clear();
        self.board = None;
        let mut page = self.page(Screen::Tab(tab), tab.name());
        page.select(self.rows[tab as usize]);
        menu.open(page);
    }

    /// Opens the search: a page of its own, so that going back leads to where the player was. With a controller, its
    /// letters come along.
    fn seek(&mut self, menu: &mut Menu) {
        let Some(open) = self.open.last().filter(|o| !o.plain && !matches!(o.screen, Screen::Failed(_))) else { return };
        let is_here = open.seeks || !open.search.is_empty() || matches!(open.screen, Screen::Rename(_));
        if !is_here {
            let screen = if pages::hint(&open.screen).is_some() { open.screen } else { Screen::Tab(Tab::Wardrobe) };
            let page = self.page_with(screen, "Search", String::new(), true);
            menu.push(page);
        }
        let has_pad = self.inputs.device() != Device::Keyboard;
        if has_pad {
            self.board = self.open.last().map(|o| (o.id, FIRST_LETTER));
            self.version += 1;
        }
        if has_pad || !is_here {
            self.sound(Sound::Enter);
        }
    }

    /// Puts the letters away because the player went back from them. What they typed stays, to go through what it
    /// found; VIper has closed the page, so it is made again.
    fn end_typing(&mut self, menu: &mut Menu, page: u32) {
        self.board = None;
        let Some(o) = self.open.iter().find(|o| o.id == page).filter(|o| !o.search.is_empty()) else { return };
        let (screen, title, text, seeks) = (o.screen, o.title.clone(), o.search.clone(), o.seeks);
        self.open.retain(|o| o.id < page);
        let page = self.page_with(screen, &title, text, seeks);
        menu.push(page);
        self.sound(Sound::Back);
    }

    /// Types the chosen letter, as if there were a keyboard.
    fn type_letter(&mut self, g: &Game<'_>, menu: &mut Menu, at: usize) {
        let input = match letter(at) {
            '<' => Input::Erase,
            '_' => Input::Char(' '),
            // A name begins with a capital letter, and so do its other words.
            c if !matches!(self.open.last(), Some(Open { screen: Screen::Rename(_), search, .. }) if search.is_empty() || search.ends_with(' ')) => {
                Input::Char(c.to_ascii_lowercase())
            }
            c => Input::Char(c),
        };
        // With nothing left to erase it would go back.
        let is_empty = self.open.last().is_none_or(|o| o.search.is_empty());
        let event = if input == Input::Erase && is_empty { None } else { menu.input(input) };
        self.sound(match (&event, input) {
            (None, _) => Sound::No,
            (_, Input::Erase) => Sound::Back,
            _ => Sound::Turn,
        });
        if let Some(event) = event {
            self.searched(menu, event);
        }
        self.refresh(menu);
        self.follow(g, menu);
    }

    /// Something was typed or erased.
    fn searched(&mut self, menu: &mut Menu, event: Event) {
        let Event::Search { page, text } = event else { return };
        self.forget_left(page);
        let Some(o) = self.open.last_mut() else { return };
        // `/` opens the search, and a letter with Ctrl is no letter: neither is what the player looks for.
        if text == "/" || text.len() > o.search.len() && self.inputs.is_with_ctrl() {
            if let Some(p) = menu.page_mut() {
                p.search = Some(o.search.clone());
                p.select(self.light.as_ref().filter(|l| l.page == page).map_or(0, |l| l.row));
            }
            return;
        }
        o.search = text;
        o.top = 0;
        self.version += 1;
    }

    /// Looks at what the rows depend on.
    fn look(&mut self, g: &Game<'_>) {
        self.look_at = g.now_ms() + LOOK_MS;
        let app = &self.app;
        let (dresser, people, keeper) = (app.dresser(), app.people(), app.keeper());
        let (model, kept) = (people::model_now(g), keeper.kept());
        let lead = people.lead(g, kept);
        let person = self.open.last().and_then(|o| if let Screen::Person(who) = o.screen { Some(who) } else { None });
        // Asked once, and before the rest: what an expression borrows it keeps until its statement ends.
        let plain = app.panel().is_broken();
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
            plain,
            photos: app.settings().pictures && !plain && !app.photos().is_broken(),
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
            self.board = self.board.filter(|b| b.0 <= page);
            self.sound(Sound::Back);
        }
    }

    fn sound(&self, sound: Sound) {
        sounds::play(self.app.settings().sounds, sound);
    }

    /// The sound of a step.
    fn step(&mut self) {
        self.steps += 1;
        self.sound(Sound::step(self.steps));
    }

    /// How the buttons are called now.
    fn names(&self) -> Names {
        Names::of(self.now.settings.buttons, self.inputs.device())
    }

    /// What the highlighted row sounds like when it is chosen.
    fn sound_of(&self, act: &Act) -> Option<Sound> {
        let w = self.app.wardrobe();
        Some(match act {
            Act::Nothing => return None,
            Act::Open(_) | Act::Retry => Sound::Enter,
            Act::Piece(_) | Act::Ink(..) if self.pick(&w).is_some_and(|p| self.is_worn(&w, p)) => Sound::Off,
            Act::TakeOff(_) | Act::DropOutfit(_) | Act::PutBack | Act::Forget | Act::OwnLook(_) | Act::OwnBody | Act::Slide(_) | Act::Glass | Act::DropPictures => Sound::Off,
            Act::Turn(_) | Act::Look | Act::Size | Act::Sounds | Act::Buttons | Act::Tint | Act::ClothesOf | Act::Layering | Act::KeepClothes | Act::BodyType | Act::GuiseLook(_) => Sound::Turn,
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
        open.icons = has_icons(&open.screen, &open.entries);
        let (row, was_plain) = (page.selected().min(open.entries.len().saturating_sub(1)), open.plain);
        open.plain = self.now.plain;
        let open = &self.open[self.open.len() - 1];
        if was_plain == open.plain {
            page.set_rows(self.rows_of(open));
        } else {
            // The mod's own screen is gone: from now on VIper draws the page.
            *page = self.made(self.open.len() - 1);
        }
        page.select(row);
    }

    // --- The highlighted row --------------------------------------------------------------------

    fn entry(&self) -> Option<&Entry> {
        let (open, light) = (self.open.last()?, self.light.as_ref()?);
        open.entries.get(light.row)
    }

    /// Follows the highlighted row.
    fn follow(&mut self, g: &Game<'_>, menu: &Menu) {
        let depth = self.open.len().saturating_sub(1);
        let (Some(page), Some(open)) = (menu.page(), self.open.last_mut()) else { return };
        let row = page.selected();
        let Some(e) = open.entries.get(row) else {
            self.light = None;
            return;
        };
        open.top = if open.icons {
            // One screen after the other, as on a phone.
            let cells = cells(self.board.is_some());
            row / cells * cells
        } else {
            window(open.top, row, open.entries.len(), ROWS)
        };
        if let (Screen::Tab(tab), 0) = (open.screen, depth) {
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
        if has_moved && self.run.is_none() && self.board.is_none() {
            self.step();
        }
    }

    /// Chooses the row the player went to; VIper's menu is already somewhere else.
    fn select(&mut self, g: &Game<'_>, menu: &mut Menu, row: usize) {
        if let Some(p) = menu.page_mut() {
            p.select(row);
        }
        self.follow(g, menu);
    }

    /// The row the player was on, if it is still that page.
    fn row_on(&self, page: u32) -> Option<usize> {
        self.light.as_ref().filter(|l| l.page == page).map(|l| l.row)
    }

    /// VIper's menu went to `row`.
    fn went(&mut self, g: &Game<'_>, menu: &mut Menu, page: u32, row: usize) {
        let Some(from) = self.row_on(page) else { return };
        let Some(open) = self.open.last().filter(|o| o.id == page) else { return };
        let (count, icons, paging) = (open.entries.len(), open.icons, self.inputs.is_paging());
        let to = if self.board.is_some() {
            self.on_letters(way(from, row, count.max(BOARD_ROWS), paging));
            from
        } else if icons {
            moved(from, way(from, row, count, paging), count, CELLS)
        } else {
            paged(from, row, count, ROWS)
        };
        self.select(g, menu, to);
    }

    /// Goes to another letter.
    fn on_letters(&mut self, way: Way) {
        let Some((_, at)) = &mut self.board else { return };
        let to = on_board(*at, way);
        if core::mem::replace(at, to) != to {
            self.step();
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
        }
    }

    /// Turns what the highlighted row has more or less of, or several of.
    fn turned(&mut self, g: &Game<'_>, right: bool) {
        let Some((act, looks)) = self.light.as_ref().map(|l| (l.act.clone(), l.looks.len())) else { return };
        let mut answer = Ok(());
        match act {
            Act::Tint => self.turn_tint(right),
            Act::Slide(i) => self.app.body().turn(g, i, right),
            Act::BodyType => self.app.body().next_type(g, right),
            Act::FaceHeight => self.app.guise().raise(g, Some(right)),
            Act::GuiseLook(who) => self.app.guise().turn(who, right),
            Act::Turn(which) if self.now.settings.is_on(which) == right => return,
            Act::Turn(which) => answer = self.switch(g, which, right),
            _ if !side_word(&act).is_empty() => answer = self.choose(g, &act, right),
            _ if looks > 1 => self.turn_look(g, right),
            _ => return,
        }
        match (&answer, act) {
            (Err(why), _) => {
                dress::tell(g, why);
                self.sound(Sound::No);
            }
            (_, Act::Slide(_) | Act::FaceHeight | Act::Glass) => self.step(),
            _ => self.sound(Sound::Turn),
        }
        self.look(g);
        // A switch turns by itself, even if that didn't work.
        self.version += 1;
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

    // --- Photos ---------------------------------------------------------------------------------

    /// What a photo of the highlighted row would be of, and the clothes on it.
    fn subject(&self, w: &Wardrobe) -> Option<(Key, Vec<Item>)> {
        Some(match self.pick(w)? {
            Pick::Piece(i) => {
                w.find(i.hash)?.place?;
                (Key::of(i), Vec::from([i]))
            }
            Pick::Outfit(n) => w.outfits.get(n as usize).map(|o| (Key::of_outfit(o.hash), o.items.clone()))?,
            Pick::Saved(n, Part::All) => self.saved(n).map(|o| (Key::of_items(&o.items), o.items))?,
            _ => return None,
        })
    }

    /// The photos that suit a row, the best one first: of what is worn of the piece, of its own styles, and of
    /// its other colors.
    fn keys_of(&self, w: &Wardrobe, e: &Entry) -> Vec<Key> {
        match e.act {
            Act::Piece(i) => {
                let looks = w.looks(i, self.now.limit());
                let item = |l: &Look| w.pieces.get(l.0 as usize).map(|p| Item { hash: p.hash, variant: l.1 });
                let rank = |l: &Look| match item(l) {
                    Some(it) if self.now.worn.items.contains(&it) => 0,
                    _ if l.0 == i => 1,
                    _ => 2,
                };
                (0..3).flat_map(|r| looks.iter().filter(move |l| rank(l) == r)).filter_map(item).map(Key::of).collect()
            }
            Act::Outfit(n) => w.outfits.get(n as usize).map(|o| Key::of_outfit(o.hash)).into_iter().collect(),
            Act::Open(Screen::SavedOne(n)) => self.saved(n).map(|o| Key::of_items(&o.items)).into_iter().collect(),
            _ => Vec::new(),
        }
    }

    /// Whether a row of the page on the screen could have a photo and has none.
    fn lacks_photo(&self, w: &Wardrobe, row: usize) -> bool {
        let Some(e) = self.open.last().and_then(|o| o.entries.get(row)) else { return false };
        let keys = self.keys_of(w, e);
        !keys.is_empty() && !keys.iter().any(|k| self.app.photos().has(*k))
    }

    /// Where the movie finds the photo of a row. The highlighted one shows the look that is chosen.
    fn photo_of(&self, g: &Game<'_>, w: &Wardrobe, e: &Entry, is_lit: bool) -> String {
        let photos = self.app.photos();
        let lit = if is_lit { self.subject(w).map(|s| s.0).filter(|k| photos.has(*k)) } else { None };
        let key = lit.or_else(|| self.keys_of(w, e).into_iter().find(|k| photos.has(*k)));
        key.and_then(|k| photos.path(g, k)).unwrap_or_default()
    }

    /// How far the character is with what the highlighted row shows.
    fn pose(&self, g: &Game<'_>, w: &Wardrobe) -> Pose {
        let (Some((key, items)), Some(pick)) = (self.subject(w), self.pick(w)) else { return Pose::Hopeless };
        let dresser = self.app.dresser();
        let is_on = match dresser.trial() {
            Some((p, Phase::Misfit(_))) if p == pick => return Pose::Hopeless,
            Some((p, phase)) => p == pick && phase == Phase::On,
            None => self.is_worn(w, pick),
        };
        if self.fitting.why(pick).is_some() {
            return Pose::Hopeless;
        }
        if !is_on || !dresser.is_settled() {
            return Pose::Coming;
        }
        let drawn = g.player().map(|p| fast::drawn(&p)).unwrap_or_default();
        let is_seen = |i: &Item| !dress::must_show(w, i.hash) || drawn.contains(&i.hash) || catalog::shape(i.hash, i.variant).is_none();
        if items.iter().all(is_seen) { Pose::There(key) } else { Pose::Coming }
    }

    /// Takes a photo of what the highlighted row shows as soon as it can be seen, and goes on to the next row
    /// if the player wants all of a list.
    fn snap(&mut self, g: &Game<'_>, menu: &mut Menu, w: &Wardrobe) {
        let (app, now) = (self.app.clone(), g.now_ms());
        let photos = app.photos();
        if let Some(why) = photos.complaint() {
            self.run = None;
            dress::tell(g, why);
        }
        if !self.now.photos {
            (self.ready, self.run) = (None, None);
            return;
        }
        let is_free = self.is_calm && self.now.coming.is_none() && self.now.guise.coming.is_none();
        let pose = if is_free { self.pose(g, w) } else { Pose::Away };
        let key = if let Pose::There(key) = pose { Some(key) } else { None };
        if let Some(taken) = photos.taken(g, key) {
            self.is_away = taken == Taken::Away;
        }
        let view = self.view.filter(|v| self.own_view.is_none() && self.entry().is_some_and(|e| e.view == *v));
        let ready = key.filter(|k| view.is_some() && !photos.has(*k) && app.studio().is_still());
        match (self.ready, ready, view) {
            (Some((was, since)), Some(key), Some(view)) if was == key => {
                if now >= since + photos::wait_of(&view) {
                    photos.shoot(g, key, photos::part_of(&view));
                }
            }
            _ => self.ready = ready.map(|k| (k, now)),
        }
        let Some(mut run) = self.run.take() else { return };
        let Some(open) = self.open.last().filter(|o| o.id == run.page()) else { return };
        let pose = if self.is_away { Pose::Away } else { pose };
        match run.step(now, pose, open.entries.len(), |row| self.lacks_photo(w, row)) {
            Next::Stay => self.run = Some(run),
            Next::Go(row) => {
                if let Some(page) = menu.page_mut() {
                    page.select(row);
                    self.run = Some(run);
                }
            }
            Next::Done => dress::tell(g, &run.report()),
        }
    }

    /// The player pressed something while the photos of a list are taken: that ends it.
    fn stop_run(&mut self, g: &Game<'_>) -> bool {
        let Some(run) = self.run.take() else { return false };
        dress::tell(g, &run.report());
        true
    }

    // --- What a row does ------------------------------------------------------------------------

    /// The next choice of a setting, or the one before.
    fn choose(&self, g: &Game<'_>, act: &Act, right: bool) -> Answer {
        self.app.change_settings(g, |s| match act {
            Act::Look => s.theme = settings::turn(&Theme::ALL, s.theme, right),
            Act::Size => s.size = settings::turn(&Size::ALL, s.size, right),
            Act::Glass => s.glass = settings::glass_turned(s.glass, right),
            Act::Sounds => s.sounds = settings::turn(&Set::ALL, s.sounds, right),
            Act::Buttons => s.buttons = settings::turn(&Buttons::ALL, s.buttons, right),
            Act::ClothesOf => s.clothes_of = settings::turn(&settings::CLOTHES_OF, s.clothes_of, right),
            Act::Layering => s.layering = settings::turn(&Mode::ALL, s.layering, right),
            Act::KeepClothes => s.keep_clothes = settings::turn(&Keep::ALL, s.keep_clothes, right),
            _ => {}
        })
    }

    fn switch(&self, g: &Game<'_>, which: Switch, on: bool) -> Answer {
        self.app.change_settings(g, |s| s.set(which, on))?;
        match which {
            Switch::SmoothCamera if !on => smooth::remove(),
            Switch::SmoothCamera if !self.app.smooth_camera(g) => return Err(NOT_SMOOTH.to_string()),
            Switch::KeepCharacter => self.app.keeper().set_keeping(g, on, &self.app.people()),
            _ => {}
        }
        Ok(())
    }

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
            Act::Turn(which) => self.switch(g, which, !self.now.settings.is_on(which))?,
            Act::Glass => self.app.change_settings(g, |s| s.glass = 0)?,
            Act::Look | Act::Size | Act::Sounds | Act::Buttons | Act::ClothesOf | Act::Layering | Act::KeepClothes => self.choose(g, &act, true)?,
            Act::Tint => self.turn_tint(true),
            Act::Shoot => {
                if !(self.now.settings.live_preview && self.now.settings.camera) {
                    return Err("turn on \"Try on while scrolling\" and \"Camera shows the body part\" in the settings first".to_string());
                }
                let (Some(open), Some(page)) = (self.open.last(), menu.page_mut()) else { return Ok(()) };
                let Some(run) = Run::new(open.id, g.now_ms(), open.entries.len(), |row| self.lacks_photo(&w, row)) else {
                    dress::tell(g, "everything here has its picture");
                    return Ok(());
                };
                page.select(run.row());
                self.run = Some(run);
                // The camera goes back to where every photo of a kind is taken from.
                (self.view, self.own_view) = (None, None);
            }
            Act::DropPictures => {
                self.app.photos().drop_all(g);
                dress::tell(g, "the old pictures are gone; new ones come while you scroll");
            }
            Act::MenuKey(key) => {
                hotkey::choose(g, key)?;
                self.app.set_key(key);
                self.look(g);
                self.version += 1;
                dress::tell(g, &format!("{key} opens this menu now"));
            }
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
        if self.now.photos {
            let photos = self.app.photos();
            card.photo = self.subject(w).and_then(|s| photos.path(g, s.0)).unwrap_or_default();
        }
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
        let (card, names, settings) = (self.card(g, w), self.names(), self.now.settings);
        let film = self.view.filter(|_| self.app.studio().is_on());
        let (Some(open), Some(first)) = (self.open.last(), self.open.first()) else { return Shown::default() };
        let row = self.light.as_ref().map_or(0, |l| l.row);
        let word = self.light.as_ref().map_or("", |l| l.word);
        let is_on = self.pick(w).is_some_and(|p| self.is_worn(w, p));
        let run = self.run.as_ref().map(Run::text);
        let line = |(i, e): (usize, &Entry)| {
            // A brand writes its name its own way.
            let label = if let Act::Open(Screen::Brand(_)) = e.act { e.icon.key() } else { e.label.clone() };
            let photo = if self.now.photos && open.icons { self.photo_of(g, w, e, i == row) } else { String::new() };
            let mut l = Line { kind: e.kind, icon: e.icon, label, detail: e.detail.clone(), mark: e.mark, photo };
            if i == row && card.of > 1 && !open.icons {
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
        // An icon has only its name beside it; what a row says at its end comes first here.
        let about = match light.filter(|_| open.icons) {
            Some(_) if card.of > 1 => joined(&format!("{} {} of {}", capital(word), card.at, card.of), &about),
            Some(e) if e.mark == Mark::None || matches!(e.mark, Mark::Number(_)) => joined(&e.detail, &about),
            _ => about,
        };
        let titles: Vec<&str> = self.open.iter().map(|o| o.title.as_str()).collect();
        let count = format!("{} / {}", crate::names::count(row + 1), crate::names::count(open.entries.len()));
        let board = self.board.map(|b| b.1);
        // With letters there, or in a search that was opened, the field shows that it waits for some.
        let is_waiting = open.search.is_empty() && (open.seeks || board.is_some());
        let hint = pages::hint(&open.screen);
        Shown {
            head: Head {
                tab: match first.screen {
                    Screen::Tab(tab) => tab as u32,
                    _ => 0,
                },
                path: path(&titles, PATH_LETTERS.saturating_sub(count.len())),
                count,
                search: if is_waiting { " ".to_string() } else { open.search.clone() },
                hint: hint.map_or_else(String::new, |h| if is_waiting || board.is_some() { h.to_string() } else { format!("{h}\t{}", names.pick("/", "Y")) }),
            },
            list: List {
                lines: open.entries.iter().enumerate().skip(open.top).take(if open.icons { cells(board.is_some()) } else { ROWS }).map(line).collect(),
                icons: open.icons,
                selected: row.saturating_sub(open.top),
                top: open.top,
                count: open.entries.len(),
                page: open.id,
            },
            about: run.or_else(|| notice::text(g.now_ms()).map(|said| clip(&said, pages::TEXT_MAX))).unwrap_or(about),
            keys: keys(&Keys {
                names,
                icons: open.icons,
                is_first: self.open.len() == 1,
                typed: !open.search.is_empty(),
                light,
                word,
                is_on,
                off: !self.worn_here(w).is_empty(),
                camera: film.is_some(),
                board: board.is_some(),
            }),
            card,
            view: film.map_or("", |v| v.name).to_string(),
            how: names.camera().to_string(),
            key: names.menu_key(&self.now.key),
            look: panel::Look { clear: settings.theme == Theme::Clear, moving: settings.moving_light, size: settings.size, glass: settings.glass },
            board,
        }
    }

    /// Puts everything away that only the open menu needs.
    fn leave(&mut self, g: &Game<'_>) {
        notice::set_up(false);
        if !self.open.is_empty() {
            self.sound(Sound::Close);
        }
        self.open.clear();
        self.board = None;
        self.light = None;
        self.view = None;
        self.own_view = None;
        (self.ready, self.run) = (None, None);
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
        self.board = None;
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
        if self.stop_run(g) && matches!(event, Event::Selected { .. } | Event::Toggled { .. } | Event::Side { .. }) {
            // The key was only to stop it.
            return Ok(());
        }
        match event {
            Event::Selected { page, .. } | Event::Toggled { page, .. } if self.board.is_some_and(|b| b.0 == page) => {
                self.forget_left(page);
                if let Some((_, at)) = self.board {
                    self.type_letter(g, menu, at);
                }
            }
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
            Event::Search { .. } => self.searched(menu, event),
            Event::Moved { page, .. } if self.inputs.steering() || self.inputs.typing() || self.inputs.is_fronting() => {
                if let Some(row) = self.row_on(page) {
                    self.select(g, menu, row);
                }
            }
            Event::Moved { page, row } => self.went(g, menu, page, row),
            Event::Side { page, right } if !self.inputs.steering() && !self.inputs.typing() => {
                self.forget_left(page);
                self.follow(g, menu);
                let way = if right { Way::Right } else { Way::Left };
                let icons = self.open.last().filter(|o| o.icons).map(|o| o.entries.len());
                match (icons, self.row_on(page)) {
                    _ if self.board.is_some() => self.on_letters(way),
                    (Some(count), Some(row)) if !self.inputs.is_shifted() => self.select(g, menu, moved(row, way, count, CELLS)),
                    _ => self.turned(g, right),
                }
            }
            Event::Left { page } if self.board.is_some_and(|b| b.0 == page) => self.end_typing(menu, page),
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

    /// What the keys and buttons do that VIper's menu doesn't know.
    fn pressed(&mut self, g: &Game<'_>, menu: &mut Menu, moves: &mut Moves) {
        if self.now.plain {
            return;
        }
        let is = |button| moves.pad & button != 0;
        let (erase, space, next) = (is(BUTTON_X), is(BUTTON_Y), is(BUTTON_R3));
        moves.next |= next;
        if self.board.is_some() {
            if self.inputs.device() == Device::Keyboard {
                // The letters come from there now.
                self.board = None;
                self.version += 1;
            } else if erase || space {
                self.type_letter(g, menu, if erase { ERASE } else { SPACE });
            }
            return;
        }
        moves.take_off |= erase;
        if moves.slash || moves.find || space {
            self.seek(menu);
        } else if let (Some(Screen::Tab(tab)), true) = (self.open.first().map(|o| o.screen), moves.tab != 0) {
            self.show_tab(menu, settings::turn(&Tab::ALL, tab, moves.tab > 0));
            self.sound(Sound::Tab);
        } else if moves.side != 0 {
            self.turned(g, moves.side > 0);
        } else {
            return;
        }
        self.refresh(menu);
        self.follow(g, menu);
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
        let mut moves = g.time("keys", || self.inputs.read(g));
        if moves != Moves::default() && self.stop_run(g) {
            moves = Moves::default();
        }
        self.pressed(g, menu, &mut moves);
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
        g.time("photos", || self.snap(g, menu, &w));
        if !self.now.plain {
            let shown = g.time("text", || self.shown(g, &w));
            g.time("screen", || self.app.panel().draw(g, &shown));
        }
    }
}

/// Two parts of a text, if there are two.
fn joined(a: &str, b: &str) -> String {
    match (a.is_empty(), b.is_empty()) {
        (true, _) => b.to_string(),
        (_, true) => a.to_string(),
        _ => clip(&format!("{a} \u{2022} {b}"), pages::TEXT_MAX),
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
        const FEW: usize = 6;
        for (count, n) in [0, 1, 5, ROWS, ROWS + 1, 40].into_iter().flat_map(|count| [(count, ROWS), (count, FEW)]) {
            let mut top = 0;
            let rows = (0..count).chain((0..count).rev()).chain([count.saturating_sub(1), 0]);
            for row in rows {
                top = window(top, row, count, n);
                assert!(top <= row && row < top + n, "{row} of {count} from {top}");
                assert!(top + n <= count || top == 0, "no empty rows");
                assert!(row == 0 || top < row, "the one above is there");
                assert!(row + 1 >= count || row + 1 < top + n, "the one below is there");
            }
        }
    }

    /// Where VIper's menu goes from a row with these keys, as in its `Menu::input`.
    fn viper(from: usize, way: Way, count: usize) -> usize {
        match way {
            Way::Up => (from + count - 1) % count,
            Way::Down => (from + 1) % count,
            Way::PageUp => from.saturating_sub(10),
            _ => (from + 10).min(count - 1),
        }
    }

    #[test]
    fn the_page_keys_leave_no_row_out() {
        const FEW: usize = 8;
        let down = |from: usize, count: usize| paged(from, viper(from, Way::PageDown, count), count, FEW);
        let up = |from: usize, count: usize| paged(from, viper(from, Way::PageUp, count), count, FEW);
        assert_eq!((down(0, 40), down(8, 40), down(29, 40), down(30, 40), down(31, 40), down(39, 40)), (8, 16, 37, 38, 39, 39));
        assert_eq!((up(39, 40), up(10, 40), up(9, 40), up(8, 40), up(3, 40), up(0, 40)), (31, 2, 1, 0, 0, 0));
        // One row at a time, and around the ends, everything is as it was.
        for count in 1..40 {
            for row in 0..count {
                for way in [Way::Up, Way::Down] {
                    assert_eq!(paged(row, viper(row, way, count), count, FEW), viper(row, way, count));
                }
                assert_eq!(paged(row, viper(row, Way::PageDown, count), count, ROWS), viper(row, Way::PageDown, count), "ten rows are as VIper's");
            }
        }
    }

    #[test]
    fn the_way_is_told_from_where_the_menu_went() {
        for count in 3..60 {
            for row in 0..count {
                for w in [Way::Up, Way::Down] {
                    assert_eq!(way(row, viper(row, w, count), count, false), w, "{w:?} from {row} of {count}");
                }
                for w in [Way::PageUp, Way::PageDown] {
                    let told = way(row, viper(row, w, count), count, true);
                    // At the ends they go nowhere, whichever it was.
                    assert!(told == w || viper(row, w, count) == row, "{w:?} from {row} of {count}: {told:?}");
                }
            }
        }
        assert_eq!((way(0, 0, 9, true), way(8, 8, 9, true), way(20, 30, 40, false)), (Way::PageUp, Way::PageDown, Way::PageDown));
    }

    #[test]
    fn icons_are_reached_from_every_side() {
        let go = |from, w, count| moved(from, w, count, CELLS);
        // Ten of them: four, four and two.
        assert_eq!((go(1, Way::Down, 10), go(5, Way::Down, 10), go(6, Way::Down, 10), go(9, Way::Down, 10)), (5, 9, 9, 1));
        assert_eq!((go(5, Way::Up, 10), go(1, Way::Up, 10), go(3, Way::Up, 10), go(8, Way::Up, 10)), (1, 9, 9, 4));
        assert_eq!((go(0, Way::Left, 10), go(9, Way::Right, 10), go(3, Way::Right, 10), go(4, Way::Left, 10)), (9, 0, 4, 3));
        assert_eq!((go(3, Way::PageDown, 40), go(39, Way::PageDown, 40), go(20, Way::PageUp, 40), go(3, Way::PageUp, 40)), (19, 39, 4, 0));
        // One row: up and down stay, left and right go around.
        assert_eq!((go(1, Way::Up, 3), go(1, Way::Down, 3), go(2, Way::Right, 3), go(0, Way::Down, 1), go(0, Way::Left, 1)), (1, 1, 0, 0, 0));
        for count in 1..70 {
            let mut seen = vec![false; count];
            let mut all = Vec::from([0]);
            while let Some(at) = all.pop() {
                if !core::mem::replace(&mut seen[at], true) {
                    all.extend([Way::Up, Way::Down, Way::Left, Way::Right, Way::PageUp, Way::PageDown].map(|w| go(at, w, count)));
                }
            }
            assert!(seen.iter().all(|s| *s), "{count}");
        }
    }

    #[test]
    fn letters_are_typed_with_a_controller() {
        let art = include_str!("../ui/Pad.hx");
        assert!(art.contains(&format!("ROWS = [\"{}\"]", BOARD.join("\", \""))), "the movie draws the same letters");
        assert_eq!((letter(0), letter(FIRST_LETTER), letter(ERASE), letter(SPACE), letter(SPACE + 2)), ('1', 'G', '<', '_', '_'));
        let mut seen = [false; SPACE + 1];
        let mut all = Vec::from([FIRST_LETTER]);
        while let Some(at) = all.pop() {
            if !core::mem::replace(&mut seen[at], true) {
                all.extend([Way::Up, Way::Down, Way::Left, Way::Right].map(|w| on_board(at, w)));
            }
        }
        assert!(seen.iter().all(|s| *s), "every letter can be reached");
        assert_eq!((on_board(SPACE, Way::Left), on_board(SPACE, Way::Right), on_board(30, Way::Left), on_board(ERASE, Way::Down)), (36, 30, SPACE, SPACE));
        assert_eq!((on_board(9, Way::Right), on_board(3, Way::Up), on_board(SPACE, Way::Down)), (0, 33, 7));
        // Every one of them can be told from VIper's rows.
        for w in [Way::Up, Way::Down] {
            assert_eq!(way(0, viper(0, w, BOARD_ROWS), BOARD_ROWS, false), w);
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
        let home = pages::entries(w, &now, &Screen::Tab(Tab::Wardrobe), "");
        let found = pages::entries(w, &now, &Screen::Tab(Tab::Wardrobe), &format!("{:08x}", w.pieces[i as usize].hash));
        let (keyboard, xbox) = (Names { pad: false, sony: false }, Names { pad: true, sony: false });
        let of = |names, light| Keys { names, icons: true, is_first: true, typed: false, light, word: "", is_on: false, off: false, camera: true, board: false };
        const ALL: &str = "\u{2190} \u{2191} \u{2193} \u{2192}";
        const SIDES: &str = "\u{2190} \u{2192}";
        assert_eq!(keys(&of(keyboard, home.first())), format!("{ALL}\tBrowse\tEnter\tOpen\tBackspace\tClose\nCtrl {SIDES}\tTabs\tTab\tNext body part"));
        assert_eq!(keys(&of(xbox, home.first())), "~xD\tBrowse\t~xA\tOpen\t~xB\tClose\n~xLB ~xRB\tTabs\t~xR3\tNext part");
        let piece = Keys { is_first: false, typed: true, word: "style", is_on: true, off: true, ..of(keyboard, found.first()) };
        assert_eq!(keys(&piece), format!("{ALL}\tBrowse\tEnter\tTake off\tBackspace\tErase\nShift {SIDES}\tStyle\tTab\tNext body part\tDelete\tTake off"));
        let sony = Names { pad: true, sony: true };
        assert_eq!(keys(&Keys { names: sony, ..piece }), "~pD\tBrowse\t~pA\tTake off\t~pB\tBack\n~pLT ~pRT\tStyle\t~pR3\tNext part\t~pX\tTake off");
        assert_eq!(keys(&Keys { board: true, ..of(sony, None) }), "~pD\tLetters\t~pA\tType\t~pB\tDone\n~pX\tErase\t~pY\tSpace");
        for e in &pages::entries(w, &now, &Screen::Tab(Tab::Settings), "") {
            let text = keys(&Keys { icons: false, word: side_word(&e.act), camera: false, ..of(keyboard, Some(e)) });
            let can_turn = matches!(e.kind, Kind::Switch(_) | Kind::Choice | Kind::Slider);
            assert_eq!(text.contains(&format!("\t{SIDES}\t")), can_turn, "{}: {text}", e.label);
            assert!(text.split(['\t', '\n']).count() <= 16, "no more than 8 keys");
        }
    }

    #[test]
    fn the_buttons_have_the_names_of_what_is_used() {
        let name = |chosen, used| Names::of(chosen, used).pick("Enter", "A");
        assert_eq!((name(Buttons::Automatic, Device::Keyboard), name(Buttons::Automatic, Device::Xbox)), ("Enter".into(), "~xA".into()));
        assert_eq!((name(Buttons::Automatic, Device::PlayStation), name(Buttons::Keyboard, Device::Xbox)), ("~pA".into(), "Enter".into()));
        assert_eq!((name(Buttons::Xbox, Device::Keyboard), name(Buttons::PlayStation, Device::Xbox)), ("~xA".into(), "~pA".into()));
        assert_eq!(Names::of(Buttons::Xbox, Device::Keyboard).menu_key("F3"), "View + \u{2193}");
        // The movie knows all of them.
        let art = include_str!("../ui/Pad.hx");
        for button in ["LB", "RB", "LT", "RT", "R3", "D"] {
            assert!(art.contains(&format!("\"{button}\"")), "{button}");
        }
    }

    #[test]
    fn an_icon_says_what_a_row_says_at_its_end() {
        assert_eq!((joined("", "b"), joined("a", ""), joined("a", "b")), ("b".into(), "a".into(), "a \u{2022} b".into()));
        assert!(joined(&"a".repeat(100), &"b".repeat(100)).chars().count() <= pages::TEXT_MAX + 1);
    }

    #[test]
    fn reasons_are_sentences() {
        assert_eq!(sentence("this didn't load"), "This didn't load.");
        assert_eq!(sentence("Done."), "Done.");
    }
}
