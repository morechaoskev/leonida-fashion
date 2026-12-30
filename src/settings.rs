//! What the player chose on the settings page, kept in the mod's settings file.

use viper::Game;

use crate::layers::Mode;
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
    Sounds,
}

impl Switch {
    const ALL: [Switch; 8] = [
        Switch::LivePreview,
        Switch::Camera,
        Switch::SmoothCamera,
        Switch::KeepCharacter,
        Switch::CarryClothes,
        Switch::OnlyMyFit,
        Switch::ShowTeeth,
        Switch::Sounds,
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
            Switch::Sounds => "menu_sounds",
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
    pub sounds: bool,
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
            sounds: true,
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
            Switch::Sounds => &mut self.sounds,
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
        file.set("layering", layer_word(self.layering))?;
        file.set("keep_clothes", self.keep_clothes.word())?;
        file.set("show_clothes_of", of_group(self.clothes_of).2)?;
        file.save()
    }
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
        assert!(Keep::ALL.iter().all(|k| keep(k.word()) == Some(*k)));
        assert_eq!(keep(" ALWAYS "), Some(Keep::Always));
        assert!(CLOTHES_OF.iter().all(|g| group(of_group(*g).2) == Some(*g)));
        assert_eq!((keep("maybe"), layering(""), group("children")), (None, None, None));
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
            s.set(which, false);
            assert!(Switch::ALL.iter().all(|w| s.is_on(*w) == (*w != which)));
        }
    }
}
