//! What goes over what: which pieces a new one takes off, and which stay under or over it.
//!
//! This is about what looks right. What the game does is another matter: by itself, it has only one
//! necklace on, for example, so the mod has to lift its rules ([`crate::rules`]).

use crate::shelves::Slot;

/// How new clothes go together with what is worn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// Layers that belong over each other stay on: a T-shirt under a hoodie, several necklaces.
    #[default]
    Smart,
    /// Nothing comes off, apart from what a person has only one of, like a hairdo.
    Stack,
    /// One piece for each spot, like in the game's own wardrobe.
    One,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::Smart, Mode::Stack, Mode::One];

    pub const fn name(self) -> &'static str {
        match self {
            Mode::Smart => "Smart",
            Mode::Stack => "Stack everything",
            Mode::One => "One per spot",
        }
    }

    pub const fn about(self) -> &'static str {
        match self {
            Mode::Smart => "Hoodies go over T-shirts, and all jewelry, belts and tattoos add up. Two T-shirts or two hats swap.",
            Mode::Stack => "Nothing comes off unless the game can't keep both on. Expect some clothes to poke through each other.",
            Mode::One => "One piece for each spot, like in the game's own wardrobe.",
        }
    }
}

/// A part of the body that clothes lie on in layers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area {
    Torso,
    Legs,
}

/// The first layer that is a top of its own; what is below it is underwear.
const TOP: u8 = 2;
/// The first layer that can go over a dress.
const OVER_A_DRESS: u8 = 5;
/// The first layer of outerwear.
const OUTER: u8 = 6;

impl Slot {
    /// The layer it is, counted from the skin.
    pub const fn layer(self) -> Option<(Area, u8)> {
        use Slot::*;
        Some(match self {
            Bra => (Area::Torso, 0),
            BaseTop => (Area::Torso, 1),
            Tank => (Area::Torso, TOP),
            Tee => (Area::Torso, 3),
            Shirt => (Area::Torso, 4),
            Hoodie => (Area::Torso, OVER_A_DRESS),
            Vest => (Area::Torso, OUTER),
            Jacket => (Area::Torso, 7),
            Coat => (Area::Torso, 8),
            Cape => (Area::Torso, 9),
            Undies => (Area::Legs, 0),
            BaseBottom => (Area::Legs, 1),
            Bottom => (Area::Legs, TOP),
            _ => return None,
        })
    }

    /// Whether it is one piece for the torso and the legs.
    pub const fn is_whole_body(self) -> bool {
        matches!(self, Slot::Swim | Slot::Dress | Slot::Bib | Slot::Suit | Slot::Costume)
    }

    /// Whether nobody would call this part of the body bare with it on.
    pub const fn covers(self, area: Area) -> bool {
        match self {
            // The bib leaves most of the torso open.
            Slot::Bib => matches!(area, Area::Legs),
            Slot::Vest | Slot::Cape => false,
            _ if self.is_whole_body() => true,
            _ => matches!((self.layer(), area), (Some((Area::Torso, TOP..)), Area::Torso) | (Some((Area::Legs, TOP..)), Area::Legs)),
        }
    }

    /// Whether putting this on takes off a `worn` piece of another kind, or of its own kind
    /// (`same_kind`).
    pub fn takes_off(self, worn: Slot, same_kind: bool, mode: Mode) -> bool {
        use Slot::*;
        match (self, mode) {
            (Hairdo, _) => return worn == Hairdo || same_kind,
            // Whatever the mode: only one tattoo for the whole body at a time, or for a half of it.
            (AllInk, _) => return matches!(worn, Ink | AllInk),
            (Ink, _) => return same_kind || worn == AllInk,
            (_, Mode::One) => return same_kind || self.spot().takes_off(worn.spot()),
            (Many, _) => return false,
            (_, Mode::Stack) => return false,
            _ => {}
        }
        match (self.layer(), worn.layer()) {
            // Two of one layer swap; anything else goes under or over.
            (Some(new), Some(old)) => new == old,
            (Some((Area::Torso, depth)), None) => match worn {
                Dress | Suit => (TOP..OVER_A_DRESS).contains(&depth),
                Costume => depth >= TOP,
                _ => false,
            },
            (Some((Area::Legs, depth)), None) => depth >= TOP && worn.is_whole_body() && worn != Swim,
            (None, Some((area, depth))) => match self {
                Dress | Suit => (TOP..OUTER).contains(&depth),
                Bib => matches!(area, Area::Legs) && depth >= TOP,
                Costume => depth >= TOP,
                // Swimwear is for wearing on its own; clothes can go over it later.
                Swim => true,
                _ => false,
            },
            (None, None) => match (self, worn) {
                (Hat | Helmet, Hat | Helmet) => true,
                _ if self.is_whole_body() => worn.is_whole_body(),
                (One, _) => same_kind,
                _ => same_kind || self == worn,
            },
        }
    }

    /// Its spot when there is one piece for each.
    const fn spot(self) -> Spot {
        use Slot::*;
        match self {
            Tank | Tee | Shirt | Hoodie => Spot::Top,
            Vest | Jacket | Coat | Cape => Spot::Outer,
            BaseTop => Spot::BaseTop,
            Bottom => Spot::Bottom,
            BaseBottom => Spot::BaseBottom,
            Dress | Bib | Suit | Costume => Spot::Full,
            Swim => Spot::Swim,
            Bra => Spot::Bra,
            Undies => Spot::Undies,
            Socks => Spot::Socks,
            Feet => Spot::Feet,
            Hat | Helmet | Bandana => Spot::Head,
            Eyes => Spot::Eyes,
            Mask => Spot::Mask,
            Hands => Spot::Hands,
            Hairdo | Many | Ink | AllInk | One => Spot::Kind,
        }
    }
}

/// The spots of [`Mode::One`].
#[derive(Clone, Copy, PartialEq, Eq)]
enum Spot {
    Top,
    Outer,
    BaseTop,
    Bottom,
    BaseBottom,
    Full,
    Swim,
    Bra,
    Undies,
    Socks,
    Feet,
    Head,
    Eyes,
    Mask,
    Hands,
    /// Only a piece of the same kind.
    Kind,
}

impl Spot {
    fn takes_off(self, worn: Spot) -> bool {
        use Spot::*;
        match self {
            Kind => false,
            Full => matches!(worn, Full | Top | Outer | BaseTop | Bottom | BaseBottom | Swim),
            Swim => matches!(worn, Swim | Full | Top | Outer | BaseTop | Bottom | BaseBottom | Bra | Undies),
            Top | Bottom => worn == self || worn == Full,
            _ => worn == self,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Slot::*;

    fn smart(new: Slot, worn: Slot) -> bool {
        new.takes_off(worn, new == worn, Mode::Smart)
    }

    #[test]
    fn layers_that_belong_together_stay() {
        for (under, over) in [
            (Tee, Hoodie),
            (Tank, Shirt),
            (Tee, Shirt),
            (Hoodie, Jacket),
            (Shirt, Vest),
            (Jacket, Coat),
            (Bra, Tee),
            (BaseBottom, Bottom),
            (BaseBottom, Dress),
            (Dress, Jacket),
            (Swim, Bottom),
            (Swim, Hoodie),
            (Tee, Bib),
            (Dress, Hoodie),
            (Undies, Bottom),
            (Bandana, Hat),
            (Socks, Feet),
            (Eyes, Mask),
        ] {
            assert!(!smart(over, under), "{over:?} over {under:?}");
        }
        // The other way round too: what is under goes on later.
        for (under, over) in [(Tee, Hoodie), (Tank, Shirt), (BaseBottom, Dress), (Dress, Jacket), (Tee, Bib), (Bandana, Hat)] {
            assert!(!smart(under, over), "{under:?} under {over:?}");
        }
    }

    #[test]
    fn two_of_the_same_thing_swap() {
        for s in [Tee, Hoodie, Jacket, Bottom, Dress, Feet, Hat, Eyes, Mask, Hands, Hairdo, One, Bra, Swim] {
            assert!(smart(s, s), "{s:?}");
        }
        assert!(smart(Hat, Helmet) && smart(Helmet, Hat));
        assert!(!One.takes_off(One, false, Mode::Smart));
        assert!(Hairdo.takes_off(Hairdo, false, Mode::Stack));
    }

    #[test]
    fn a_dress_and_a_top_do_not_go_together() {
        assert!(smart(Dress, Tee) && smart(Dress, Bottom) && smart(Dress, Hoodie) && smart(Dress, Suit));
        assert!(smart(Tee, Dress) && smart(Bottom, Dress) && smart(Bottom, Bib) && smart(Tee, Suit));
        assert!(smart(Costume, Coat) && smart(Hoodie, Costume));
        assert!(smart(Swim, Tee) && smart(Swim, Undies) && smart(Swim, Jacket));
    }

    #[test]
    fn chains_and_tattoos_add_up() {
        for mode in [Mode::Smart, Mode::Stack] {
            assert!(!Many.takes_off(Many, true, mode));
        }
        assert!(Many.takes_off(Many, true, Mode::One) && !Many.takes_off(Many, false, Mode::One));
        // Of tattoos for the whole body only one stays on, whatever the mode. The small ones go with it.
        for mode in Mode::ALL {
            assert!(Ink.takes_off(Ink, true, mode) && !Ink.takes_off(Ink, false, mode));
            assert!(AllInk.takes_off(Ink, false, mode) && Ink.takes_off(AllInk, false, mode));
            assert!(!Ink.takes_off(Many, false, mode) && !Many.takes_off(Ink, false, mode) && !Many.takes_off(AllInk, false, mode));
        }
        assert!(!Hoodie.takes_off(Hoodie, true, Mode::Stack) && !Feet.takes_off(Feet, true, Mode::Stack));
    }

    #[test]
    fn one_per_spot_is_what_the_first_version_did() {
        let one = |new: Slot, worn: Slot| new.takes_off(worn, new == worn, Mode::One);
        assert!(one(Tee, Hoodie) && one(Tee, Dress) && !one(Tee, Bottom) && !one(Tee, Jacket) && !one(Tee, Swim));
        assert!(one(Dress, Tee) && one(Dress, Bottom) && !one(Dress, Bra) && !one(Dress, Feet));
        assert!(one(Swim, Undies) && one(Swim, Dress) && one(Hat, Bandana));
    }

    #[test]
    fn clothes_that_cover() {
        let torso: Vec<Slot> =
            [Bra, BaseTop, Tank, Tee, Vest, Jacket, Dress, Bib, Swim, Bottom].into_iter().filter(|s| s.covers(Area::Torso)).collect();
        assert_eq!(torso, [Tank, Tee, Jacket, Dress, Swim]);
        let legs: Vec<Slot> = [Undies, BaseBottom, Bottom, Dress, Bib, Tee, Coat].into_iter().filter(|s| s.covers(Area::Legs)).collect();
        assert_eq!(legs, [Bottom, Dress, Bib]);
    }
}
