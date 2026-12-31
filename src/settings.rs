//! What the player chose on the settings page, kept in the mod's settings file.

use alloc::format;
use alloc::string::String;

use viper::Game;

use crate::layers::Mode;
use crate::sounds::Set;
use crate::wardrobe::Group;

/// When the clothes a character wore come back by themselves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Keep {
    /// Also when the game takes them off in the middle of playing.
    Always,
    /// After loading, dying and switching characters.
    #[default]
    AfterLoading,
    Off,
}

impl Keep {
    pub const ALL: [Keep; 3] = [Keep::AfterLoading, Keep::Always, Keep::Off];

    pub const fn name(self) -> &'static str {
        match self {
            Keep::Always => "Always",
            Keep::AfterLoading => "After loading",
            Keep::Off => "Off",
        }
    }

    pub const fn about(self) -> &'static str {
        match self {
            Keep::AfterLoading => {
                "What you put on comes back after loading, dying, a ride or a mission. The game's own wardrobe still works."
            }
            Keep::Always => "Like After loading, and also when the game changes your clothes while you play, like in a story mission.",
            Keep::Off => "Clothes last until the game loads your character again.",
        }
    }

    const fn word(self) -> &'static str {
        match self {
            Keep::Always => "always",
            Keep::AfterLoading => "after_loading",
            Keep::Off => "off",
        }
    }
}

/// How the menu looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme {
    #[default]
    Color,
    /// Glass without any color.
    Clear,
}

impl Theme {
    pub const ALL: [Theme; 2] = [Theme::Color, Theme::Clear];

    pub const fn name(self) -> &'static str {
        match self {
            Theme::Color => "Color",
            Theme::Clear => "Clear glass",
        }
    }

    const fn word(self) -> &'static str {
        match self {
            Theme::Color => "color",
            Theme::Clear => "clear_glass",
        }
    }
}

/// How big the menu is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Size {
    Small,
    Medium,
    /// Nearly as high as the screen.
    #[default]
    Large,
}

impl Size {
    pub const ALL: [Size; 3] = [Size::Small, Size::Medium, Size::Large];

    pub const fn name(self) -> &'static str {
        match self {
            Size::Small => "Small",
            Size::Medium => "Medium",
            Size::Large => "Large",
        }
    }
}

/// Whose names the menu gives the buttons.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Buttons {
    /// Those of what the player uses.
    #[default]
    Automatic,
    Keyboard,
    Xbox,
    PlayStation,
}

impl Buttons {
    pub const ALL: [Buttons; 4] = [Buttons::Automatic, Buttons::Keyboard, Buttons::Xbox, Buttons::PlayStation];

    pub const fn name(self) -> &'static str {
        match self {
            Buttons::Automatic => "Automatic",
            Buttons::Keyboard => "Keyboard",
            Buttons::Xbox => "Xbox",
            Buttons::PlayStation => "PlayStation",
        }
    }
}

/// How far the glass can be made clearer (below 0) or darker, and by how much at once.
pub const GLASS_MOST: i32 = 100;
const GLASS_STEP: i32 = 25;

/// The glass a step clearer or darker.
pub fn glass_turned(now: i32, darker: bool) -> i32 {
    (now + if darker { GLASS_STEP } else { -GLASS_STEP }).clamp(-GLASS_MOST, GLASS_MOST)
}

/// For which bodies the menu can have clothes, the usual choice first.
pub const CLOTHES_OF: [Group; 2] = [Group::Npc, Group::Big];

/// `(name, what it means, word in the file)` of a choice in [`CLOTHES_OF`].
const fn of_group(g: Group) -> (&'static str, &'static str, &'static str) {
    match g {
        Group::Own | Group::Npc => (
            "Usual bodies",
            "Everything for bodies like Jason's and Lucia's: what the stores sell and what only NPCs wear, all in one place.",
            "npcs",
        ),
        Group::Big | Group::Child => (
            "Big bodies too",
            "Adds pages called For big bodies. Those clothes stand off everyone else and look odd without a body mod.",
            "big_bodies",
        ),
    }
}

pub const fn group_name(g: Group) -> &'static str {
    of_group(g).0
}

pub const fn group_about(g: Group) -> &'static str {
    of_group(g).1
}

const fn layer_word(m: Mode) -> &'static str {
    match m {
        Mode::Smart => "smart",
        Mode::Stack => "stack",
        Mode::One => "one",
    }
}

/// The switches of the settings page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Switch {
    LivePreview,
    Camera,
    SmoothCamera,
    KeepCharacter,
    CarryClothes,
    OnlyMyFit,
    ShowTeeth,
    MovingLight,
    Pictures,
}

impl Switch {
    const ALL: [Switch; 9] = [
        Switch::LivePreview,
        Switch::Camera,
        Switch::SmoothCamera,
        Switch::KeepCharacter,
        Switch::CarryClothes,
        Switch::OnlyMyFit,
        Switch::ShowTeeth,
        Switch::MovingLight,
        Switch::Pictures,
    ];

    const fn key(self) -> &'static str {
        match self {
            Switch::LivePreview => "live_preview",
            Switch::Camera => "camera",
            Switch::SmoothCamera => "smooth_camera",
            Switch::KeepCharacter => "keep_character",
            Switch::CarryClothes => "carry_clothes",
            Switch::OnlyMyFit => "only_my_fit",
            Switch::ShowTeeth => "show_teeth",
            Switch::MovingLight => "moving_background",
            Switch::Pictures => "pictures",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub live_preview: bool,
    pub camera: bool,
    pub smooth_camera: bool,
    pub keep_character: bool,
    /// What the player wears stays on when they take a look or turn into somebody.
    pub carry_clothes: bool,
    pub only_my_fit: bool,
    /// The lips open while grills are picked.
    pub show_teeth: bool,
    /// Light moves in the menu's glass.
    pub moving_light: bool,
    /// Photos beside the names, taken while the player looks around.
    pub pictures: bool,
    pub sounds: Set,
    pub theme: Theme,
    pub size: Size,
    /// How clear (−100) or dark (100) the glass is.
    pub glass: i32,
    pub buttons: Buttons,
    pub layering: Mode,
    pub keep_clothes: Keep,
    /// The last group of clothes the menu shows.
    pub clothes_of: Group,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            live_preview: true,
            camera: true,
            smooth_camera: true,
            keep_character: true,
            carry_clothes: true,
            only_my_fit: true,
            show_teeth: true,
            moving_light: true,
            // Until they are better than photos of the character.
            pictures: false,
            sounds: Set::default(),
            theme: Theme::default(),
            size: Size::default(),
            glass: 0,
            buttons: Buttons::default(),
            layering: Mode::default(),
            keep_clothes: Keep::default(),
            clothes_of: Group::default(),
        }
    }
}

impl Settings {
    fn place(&mut self, s: Switch) -> &mut bool {
        match s {
            Switch::LivePreview => &mut self.live_preview,
            Switch::Camera => &mut self.camera,
            Switch::SmoothCamera => &mut self.smooth_camera,
            Switch::KeepCharacter => &mut self.keep_character,
            Switch::CarryClothes => &mut self.carry_clothes,
            Switch::OnlyMyFit => &mut self.only_my_fit,
            Switch::ShowTeeth => &mut self.show_teeth,
            Switch::MovingLight => &mut self.moving_light,
            Switch::Pictures => &mut self.pictures,
        }
    }

    pub fn is_on(mut self, s: Switch) -> bool {
        *self.place(s)
    }

    pub fn set(&mut self, s: Switch, on: bool) {
        *self.place(s) = on;
    }

    /// Reads them; what is missing or makes no sense is as in a new installation.
    pub fn load(g: &Game<'_>) -> Self {
        let (file, mut s) = (g.settings(), Settings::default());
        for which in Switch::ALL {
            if let Some(on) = file.get_bool(which.key()) {
                s.set(which, on);
            }
        }
        if let Some(word) = file.get("menu_sounds") {
            s.sounds = sounds(&word).unwrap_or_default();
        }
        if let Some(word) = file.get("menu_look") {
            s.theme = theme(&word).unwrap_or_default();
        }
        if let Some(word) = file.get("menu_size") {
            s.size = named(&Size::ALL, Size::name, &word).unwrap_or_default();
        }
        if let Some(word) = file.get("liquid_glass") {
            s.glass = glass(&word).unwrap_or_default();
        }
        if let Some(word) = file.get("buttons_shown") {
            s.buttons = named(&Buttons::ALL, Buttons::name, &word).unwrap_or_default();
        }
        if let Some(word) = file.get("layering") {
            s.layering = layering(&word).unwrap_or_default();
        }
        if let Some(word) = file.get("keep_clothes") {
            s.keep_clothes = keep(&word).unwrap_or_default();
        }
        if let Some(word) = file.get("show_clothes_of") {
            s.clothes_of = group(&word).unwrap_or_default();
        }
        s
    }

    pub fn save(&self, g: &Game<'_>) -> viper::Result<()> {
        let file = g.settings();
        for which in Switch::ALL {
            file.set(which.key(), self.is_on(which))?;
        }
        file.set("menu_sounds", lower(self.sounds.name()))?;
        file.set("menu_look", self.theme.word())?;
        file.set("menu_size", lower(self.size.name()))?;
        file.set("liquid_glass", format!("{}", self.glass))?;
        file.set("buttons_shown", lower(self.buttons.name()))?;
        file.set("layering", layer_word(self.layering))?;
        file.set("keep_clothes", self.keep_clothes.word())?;
        file.set("show_clothes_of", of_group(self.clothes_of).2)?;
        file.save()
    }
}

fn lower(name: &str) -> String {
    name.to_ascii_lowercase()
}

/// The choice that is called `word`.
fn named<T: Copy>(all: &[T], name: fn(T) -> &'static str, word: &str) -> Option<T> {
    all.iter().copied().find(|x| word.trim().eq_ignore_ascii_case(name(*x)))
}

/// Before there were several sets, it was only on or off.
fn sounds(word: &str) -> Option<Set> {
    match word.trim() {
        "true" => Some(Set::default()),
        "false" => Some(Set::Off),
        word => named(&Set::ALL, Set::name, word),
    }
}

fn glass(word: &str) -> Option<i32> {
    word.trim().parse::<i32>().ok().map(|n| n.clamp(-GLASS_MOST, GLASS_MOST))
}

fn theme(word: &str) -> Option<Theme> {
    Theme::ALL.into_iter().find(|t| word.trim().eq_ignore_ascii_case(t.word()))
}

fn layering(word: &str) -> Option<Mode> {
    Mode::ALL.into_iter().find(|m| word.trim().eq_ignore_ascii_case(layer_word(*m)))
}

fn keep(word: &str) -> Option<Keep> {
    Keep::ALL.into_iter().find(|k| word.trim().eq_ignore_ascii_case(k.word()))
}

fn group(word: &str) -> Option<Group> {
    CLOTHES_OF.into_iter().find(|g| word.trim().eq_ignore_ascii_case(of_group(*g).2))
}

/// The one after `now` in a list of choices, or before it.
pub fn turn<T: Copy + PartialEq>(all: &[T], now: T, forward: bool) -> T {
    let at = all.iter().position(|x| *x == now).unwrap_or(0);
    all[(at + if forward { 1 } else { all.len() - 1 }) % all.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_are_found_again() {
        assert!(Mode::ALL.iter().all(|m| layering(layer_word(*m)) == Some(*m)));
        assert!(Theme::ALL.iter().all(|t| theme(t.word()) == Some(*t)));
        assert!(Keep::ALL.iter().all(|k| keep(k.word()) == Some(*k)));
        assert_eq!(keep(" ALWAYS "), Some(Keep::Always));
        assert!(CLOTHES_OF.iter().all(|g| group(of_group(*g).2) == Some(*g)));
        assert_eq!((keep("maybe"), layering(""), group("children")), (None, None, None));
        assert!(Set::ALL.iter().all(|x| sounds(&lower(x.name())) == Some(*x)));
        assert_eq!((sounds("true"), sounds("false"), sounds("loud")), (Some(Set::Taps), Some(Set::Off), None));
        assert!(Size::ALL.iter().all(|x| named(&Size::ALL, Size::name, &lower(x.name())) == Some(*x)));
        assert!(Buttons::ALL.iter().all(|x| named(&Buttons::ALL, Buttons::name, &lower(x.name())) == Some(*x)));
        assert_eq!((glass("-25"), glass(" 400 "), glass("dark")), (Some(-25), Some(100), None));
    }

    #[test]
    fn the_glass_stops_at_both_ends() {
        assert_eq!((glass_turned(0, true), glass_turned(-100, false), glass_turned(100, true)), (25, -100, 100));
        assert_eq!((0..8).fold(-100, |g, _| glass_turned(g, true)), 100);
    }

    #[test]
    fn choices_go_around() {
        assert_eq!(turn(&Keep::ALL, Keep::Off, true), Keep::AfterLoading);
        assert_eq!(turn(&Keep::ALL, Keep::AfterLoading, false), Keep::Off);
        assert_eq!(turn(&Mode::ALL, Mode::Smart, true), Mode::Stack);
    }

    #[test]
    fn a_switch_changes_only_itself() {
        for which in Switch::ALL {
            let mut s = Settings::default();
            Switch::ALL.iter().for_each(|w| s.set(*w, true));
            s.set(which, false);
            assert!(Switch::ALL.iter().all(|w| s.is_on(*w) == (*w != which)));
        }
    }
}
