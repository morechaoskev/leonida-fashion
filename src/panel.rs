//! The mod's own screen, drawn by the movie in `ui/Wardrobe.hx`. The movie only gets what changed
//! since the last time, so scrolling stays quick. If it doesn't load, the menu falls back to
//! VIper's own look.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::icons::Icon;
use crate::settings::Size;
use viper::{Error, Game, Movie, MovieArg, Result};

static MOVIE: &[u8] = include_bytes!("wardrobe.gfx");

/// How many rows a page of settings has room for, how many icons any other page, and how many of those are side by side.
pub const ROWS: usize = 10;
pub const CELLS: usize = 16;
pub const COLUMNS: usize = 4;
/// How many letters are side by side on the board for typing with a controller.
pub const LETTERS: usize = 10;
/// How long the movie may take to run its first frame before the menu does without it.
const LOAD_MS: u64 = 4_000;
/// What the screen can do without: if the movie can't do one of these, the rest of it stays.
const EXTRAS: [&str; 6] = ["root.wf_look", "root.wf_key", "root.wf_view", "root.wf_foot", "root.wf_card", "root.wf_board"];

/// The top of the panel.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Head {
    /// The section that is open, 0 to 4.
    pub tab: u32,
    pub path: String,
    /// "14 / 248".
    pub count: String,
    pub search: String,
    /// What the empty search field says, and behind a tab the key for it; "" for a page without one.
    pub hint: String,
}

/// What kind of row it is, as the movie calls it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Action,
    Page,
    Choice,
    /// From less to more; what is written next to it is where it is, from −100 to 100.
    Slider,
    Switch(bool),
    Message,
}

impl Kind {
    const fn letter(self) -> char {
        match self {
            Kind::Action => 'a',
            Kind::Page => 's',
            Kind::Choice => 'v',
            Kind::Slider => 'b',
            Kind::Switch(false) => '0',
            Kind::Switch(true) => '1',
            Kind::Message => 'm',
        }
    }
}

/// The sign at the end of a row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mark {
    #[default]
    None,
    /// It is worn.
    On,
    Loading,
    /// How many there are, on the corner of the icon.
    Number(u32),
}

impl Mark {
    fn sign(self) -> String {
        match self {
            Mark::None => "0".into(),
            Mark::On => "1".into(),
            Mark::Loading => "2".into(),
            Mark::Number(n) => format!("n{n}"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub kind: Kind,
    pub icon: Icon,
    /// What it is called; `@` and a number for a brand, which has its own way to write that.
    pub label: String,
    pub detail: String,
    pub mark: Mark,
    /// Where the movie finds its photo; "" shows the icon.
    pub photo: String,
}

/// The rows on the screen.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct List {
    /// At most [`ROWS`], or [`CELLS`] if they are icons.
    pub lines: Vec<Line>,
    /// Icons side by side instead of rows.
    pub icons: bool,
    /// The highlighted one of `lines`.
    pub selected: usize,
    /// How many rows come before them, and how many there are in all.
    pub top: usize,
    pub count: usize,
    /// A new number makes the list slide in.
    pub page: u32,
}

/// What the text on the card means.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    #[default]
    Plain,
    Good,
    Warning,
}

/// What the card says about the highlighted piece.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Nothing,
    /// It is only tried on.
    Preview,
    Wearing,
    Loading,
    /// It has no shape for this character.
    Misfit,
}

/// The card of the highlighted piece; without a title there is none.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Card {
    pub title: String,
    pub place: String,
    pub icon: Icon,
    /// Where the movie finds its photo; "" shows the icon.
    pub photo: String,
    /// The letter of a color for each style, if colors are what they differ in.
    pub tints: String,
    pub style: String,
    /// Style `at` of `of`.
    pub at: usize,
    pub of: usize,
    pub fit: String,
    pub tone: Tone,
    pub state: State,
}

/// How the menu looks: clear glass or in color, whether its background moves, how big it is, and how clear (−100) or
/// dark (100) its glass is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look {
    pub clear: bool,
    pub moving: bool,
    pub size: Size,
    pub glass: i32,
}

/// Everything on the screen.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    pub head: Head,
    pub list: List,
    /// The text under the list, and the keys: lines of `key \t what \t ...`.
    pub about: String,
    pub keys: String,
    pub card: Card,
    /// What the camera looks at, and how to move it.
    pub view: String,
    pub how: String,
    /// What closes the menu, for beside its name.
    pub key: String,
    pub look: Look,
    /// Which letter is chosen on the board, if there is one.
    pub board: Option<usize>,
}

#[derive(Default)]
enum Load {
    #[default]
    Never,
    /// Asked for at this time.
    Coming(Movie, u64),
    Ready(Movie),
    /// The menu does without it.
    Broken,
}

#[derive(Default)]
pub struct Panel {
    movie: Load,
    on: bool,
    /// What the movie shows now, and the size it was told.
    sent: Option<Shown>,
    size: (f32, f32),
    /// Which of the [`EXTRAS`] didn't work, one bit each.
    lost: u8,
}

/// How big the game's own screen is, in the pixels of its movies.
fn size() -> (f32, f32) {
    // SAFETY: the menu runs on VIper's home thread inside the hook.
    unsafe { viper_rt::ui::ui_size() }.unwrap_or((1920.0, 1080.0))
}

/// A tab or a line break would end a field.
fn field(text: &str) -> String {
    text.chars().map(|c| if c == '\t' || c == '\n' { ' ' } else { c }).collect()
}

fn lines(list: &List) -> String {
    let mut out = String::new();
    for (i, l) in list.lines.iter().take(if list.icons { CELLS } else { ROWS }).enumerate() {
        if i > 0 {
            out.push('\n');
        }
        let icon = l.icon.key();
        let (label, detail) = (field(&l.label), field(&l.detail));
        out += &format!("{}\t{icon}\t{label}\t{detail}\t{}\t{}", l.kind.letter(), l.mark.sign(), l.photo);
    }
    out
}

/// Calls a function of the movie, which are all named in `ui/WardrobeBuild.hx`.
fn call(g: &Game<'_>, movie: &Movie, lost: &mut u8, name: &str, args: &[MovieArg<'_>]) -> Result<()> {
    let extra = EXTRAS.iter().position(|x| *x == name);
    match (movie.call(g, name, args), extra) {
        (Err(e @ Error::Failed(_)), Some(at)) => {
            if *lost & (1 << at) == 0 {
                *lost |= 1 << at;
                viper::log!("the screen goes on without {name}: {e}");
            }
            Ok(())
        }
        (r, _) => r.map(|_| ()),
    }
}

impl Panel {
    /// Starts loading the movie, so that it is there when the menu opens.
    pub fn load(&mut self, g: &Game<'_>) {
        if !matches!(self.movie, Load::Never) {
            return;
        }
        self.movie = match g.load_movie(MOVIE) {
            Ok(m) => Load::Coming(m, g.now_ms()),
            Err(e) => {
                viper::log!("the screen can't be loaded, using VIper's: {e}");
                Load::Broken
            }
        };
    }

    /// Whether the menu has to do without it.
    pub fn is_broken(&self) -> bool {
        matches!(self.movie, Load::Broken)
    }

    /// The movie, once it can be called.
    fn ready(&mut self, g: &Game<'_>) -> bool {
        self.load(g);
        if let Load::Coming(m, since) = &self.movie {
            let (ready, late) = (m.ready(g), g.now_ms().saturating_sub(*since) > LOAD_MS);
            if ready {
                if let Load::Coming(m, _) = core::mem::take(&mut self.movie) {
                    self.movie = Load::Ready(m);
                }
            } else if late {
                viper::log!("the screen didn't start in time, using VIper's");
                self.give_up(g);
            }
        }
        matches!(self.movie, Load::Ready(_))
    }

    /// Shows this, as far as it isn't shown yet.
    pub fn draw(&mut self, g: &Game<'_>, new: &Shown) {
        if !self.ready(g) {
            return;
        }
        match self.send(g, new) {
            Ok(()) => {}
            // The game is making it again, after a change of the screen's size for one.
            Err(Error::NotReady) => {
                if let Load::Ready(m) = core::mem::take(&mut self.movie) {
                    self.movie = Load::Coming(m, g.now_ms());
                }
                (self.on, self.sent) = (false, None);
            }
            Err(e) => {
                viper::log!("the screen stopped working, using VIper's: {e}");
                self.give_up(g);
            }
        }
    }

    fn send(&mut self, g: &Game<'_>, new: &Shown) -> Result<()> {
        use MovieArg::{Int, Num, Str};
        let Load::Ready(movie) = &mut self.movie else { return Ok(()) };
        let (first, size, lost) = (!self.on, size(), &mut self.lost);
        if first || size != self.size {
            call(g, movie, lost, "root.wf_size", &[Num(size.0.into()), Num(size.1.into())])?;
            self.size = size;
        }
        let old = self.sent.take().unwrap_or_default();
        // In another look the movie starts from nothing, so it needs all of it again.
        let (shown, first) = (!first, first || old.look != new.look);
        if first {
            let l = new.look;
            call(g, movie, lost, "root.wf_look", &[Int(l.clear.into()), Int(l.moving.into()), Int(l.size as i32), Int(l.glass)])?;
        }
        if !shown {
            call(g, movie, lost, "root.wf_show", &[Int(1)])?;
        }
        if first || old.key != new.key {
            call(g, movie, lost, "root.wf_key", &[Str(&new.key)])?;
        }
        if first || old.view != new.view || old.how != new.how {
            call(g, movie, lost, "root.wf_view", &[Str(&new.view), Str(&new.how)])?;
        }
        if first || old.head != new.head {
            let h = &new.head;
            call(g, movie, lost, "root.wf_head", &[Int(h.tab as i32), Str(&h.path), Str(&h.count), Str(&h.search), Str(&h.hint)])?;
        }
        // Before the rows: the letters take the place of some.
        if first || old.board != new.board {
            call(g, movie, lost, "root.wf_board", &[Int(new.board.map_or(-1, |at| at as i32))])?;
        }
        if first || old.list != new.list || old.board.is_some() != new.board.is_some() {
            let l = &new.list;
            let n = |v: usize| Int(v as i32);
            call(g, movie, lost, "root.wf_rows", &[Str(&lines(l)), n(l.selected), n(l.top), n(l.count), Int(l.page as i32), Int(l.icons.into())])?;
        }
        if first || old.about != new.about || old.keys != new.keys {
            call(g, movie, lost, "root.wf_foot", &[Str(&new.about), Str(&new.keys)])?;
        }
        if first || old.card != new.card {
            let c = &new.card;
            call(
                g,
                movie,
                lost,
                "root.wf_card",
                &[
                    Str(&c.title),
                    Str(&format!("{}\t{}\t{}\t{}", field(&c.place), c.icon.key(), c.tints, c.photo)),
                    Str(&c.style),
                    Int(c.at as i32),
                    Int(c.of as i32),
                    Str(&c.fit),
                    Int(c.tone as i32),
                    Int(c.state as i32),
                ],
            )?;
        }
        if !self.on {
            match movie.show(g) {
                // It comes on a frame later; everything is sent again then.
                Err(Error::NotReady) => return Ok(()),
                r => r?,
            }
            self.on = true;
        }
        self.sent = Some(new.clone());
        Ok(())
    }

    /// Takes the screen away; the movie stays loaded for the next time.
    pub fn hide(&mut self, g: &Game<'_>) {
        if let Load::Ready(movie) = &mut self.movie {
            if self.on {
                let _ = movie.call(g, "root.wf_show", &[MovieArg::Int(0)]);
            }
            movie.hide(g);
        }
        (self.on, self.sent) = (false, None);
    }

    fn give_up(&mut self, g: &Game<'_>) {
        self.release(g);
        self.movie = Load::Broken;
        crate::dress::tell(g, "the new menu didn't start, so this is VIper's plain one. The mod's log says why");
    }

    /// Gives the movie back to the game.
    pub fn release(&mut self, g: &Game<'_>) {
        self.hide(g);
        if let Load::Coming(m, _) | Load::Ready(m) = core::mem::take(&mut self.movie) {
            m.release(g);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_are_sent_one_per_line() {
        let line = |kind, icon, label: &str, mark| Line { kind, icon, label: label.into(), detail: "x".into(), mark, photo: String::new() };
        let (tee, none) = (Icon::Art("tee", 0), Icon::None);
        let list = List {
            lines: Vec::from([line(Kind::Page, tee, "Tops", Mark::On), line(Kind::Switch(true), none, "a\tb\nc", Mark::Loading)]),
            ..Default::default()
        };
        assert_eq!(lines(&list), "s\ttee:0\tTops\tx\t1\t\n1\t\ta b c\tx\t2\t");
        let photo = Line { photo: "img://1/-2".into(), ..line(Kind::Action, tee, "Tee", Mark::None) };
        assert_eq!(lines(&List { lines: vec![photo], icons: true, ..list.clone() }), "a\ttee:0\tTee\tx\t0\timg://1/-2");
        let long = List { lines: vec![line(Kind::Message, none, "-", Mark::Number(5)); 20], ..list };
        assert_eq!(lines(&long).lines().count(), ROWS);
        assert_eq!(lines(&List { icons: true, ..long.clone() }).lines().count(), CELLS);
        assert!(lines(&long).starts_with("m\t\t-\tx\tn5\t\n"));
    }

    /// One that isn't declared stops the movie while it starts, and everything after it is missing.
    #[test]
    fn the_movie_has_every_function_the_mod_calls() {
        let (declared, set) = (include_str!("../ui/WardrobeBuild.hx"), include_str!("../ui/Wardrobe.hx"));
        let names = |text: &'static str, start: &str| -> Vec<&'static str> {
            let end = |s: &str| s.find(|c: char| !c.is_ascii_lowercase() && c != '_').unwrap_or(s.len());
            text.match_indices(start).map(|(at, _)| &text[at + start.len()..]).map(|s| &s[..end(s)]).filter(|s| !s.is_empty()).collect()
        };
        let (called, made) = (names(include_str!("panel.rs"), "\"root.wf_"), names(set, "root.wf_"));
        assert_eq!(made.len(), 10);
        for name in called.iter().chain(&made) {
            assert!(declared.contains(&format!("\"wf_{name}\"")), "{name} isn't in WardrobeBuild.hx");
            assert!(set.contains(&format!("root.wf_{name} = m.wf_{name};")), "{name} isn't set in Wardrobe.hx");
            assert!(MOVIE.windows(name.len() + 3).any(|w| w == format!("wf_{name}").as_bytes()), "{name}: build the movie again");
        }
        assert!(EXTRAS.iter().all(|x| called.contains(&&x[8..])));
    }

    #[test]
    fn the_movie_is_the_one_from_the_build() {
        assert_eq!(&MOVIE[..3], b"GFX");
        let size = u32::from_le_bytes([MOVIE[4], MOVIE[5], MOVIE[6], MOVIE[7]]);
        assert_eq!(size as usize, MOVIE.len());
    }
}
