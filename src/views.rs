//! Which part of the body the camera shows for each kind of piece, and from which side.

use core::f32::consts::PI;

use crate::body::Area;
use crate::kinds::PLACES;
use crate::shelves::{Place, Shelf, Slot, STEP};

/// A view of the character: heights are in meters from the hips, `turn` is the angle from the front
/// (above 0: towards the character's left side).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub name: &'static str,
    pub height: f32,
    pub distance: f32,
    pub turn: f32,
}

const fn view(name: &'static str, height: f32, distance: f32) -> View {
    View { name, height, distance, turn: 0.0 }
}

/// The angle that shows one side, and the one that shows a bit of it.
const SIDE: f32 = 0.95;
const BIT: f32 = 0.45;

// The heights and distances are close to those of KucaMeow's Appearance Menu (GPL-3.0-or-later).
pub const WHOLE: View = view("Whole body", 0.0, 2.9);
const DRESS: View = view("Whole body", 0.0, 2.6);
pub const FACE: View = view("Face", 0.64, 0.75);
/// The height is between that of a man and of a woman: [`crate::fast::mouth`] knows better.
pub const MOUTH: View = view("Mouth", 0.62, 0.46);
const HAIR: View = view("Hair", 0.66, 0.9);
const HEAD: View = view("Head", 0.7, 1.1);
const SCALP: View = View { turn: PI, ..view("Back of the head", 0.7, 0.9) };
const NECK: View = view("Neck", 0.42, 1.0);
const NAPE: View = view("Neck", 0.52, 0.8);
pub const UPPER: View = view("Upper body", 0.28, 1.8);
const JACKET: View = view("Upper body", 0.2, 2.1);
const CHEST: View = view("Chest", 0.3, 1.35);
const ARMS: View = view("Arms", 0.2, 1.7);
const HANDS: View = view("Hands", -0.08, 1.4);
const WAIST: View = view("Waist", 0.0, 1.2);
pub const LEGS: View = view("Legs", -0.4, 2.0);
const THIGHS: View = view("Legs", -0.2, 1.6);
const SHOES: View = view("Shoes", -0.85, 1.3);
const ANKLES: View = view("Ankles", -0.8, 1.3);
const BACK: View = View { turn: PI, ..view("Back", 0.25, 1.9) };

/// What the Tab key goes through.
pub const TOUR: [View; 10] = [WHOLE, FACE, HAIR, NECK, UPPER, HANDS, WAIST, LEGS, SHOES, BACK];

/// The step after `now` in [`TOUR`], or the one before.
pub fn next(now: &str, back: bool) -> View {
    let len = TOUR.len();
    match TOUR.iter().position(|v| v.name == now) {
        Some(i) => TOUR[(i + if back { len - 1 } else { 1 }) % len],
        None => TOUR[0],
    }
}

/// Whether a place's name has a word.
fn says(place: &str, word: &str) -> bool {
    place.split(|c: char| !c.is_ascii_alphabetic()).any(|w| w.eq_ignore_ascii_case(word))
}

impl View {
    /// The side a place is on: "Elbow, left back" is seen from the left and behind.
    fn on_the_side_of(self, spot: &str) -> View {
        let behind = self.turn != 0.0 || says(spot, "back");
        let away = match (says(spot, "left") || says(spot, "lef"), says(spot, "right")) {
            (true, false) => 1.0,
            (false, true) => -1.0,
            _ => 0.0,
        };
        let turn = match (behind, away == 0.0) {
            (false, _) => SIDE * away,
            (true, true) => PI,
            // The back itself is seen from behind, a little to the side.
            (true, false) if self.turn != 0.0 => (PI - BIT) * away,
            (true, false) => (PI - SIDE) * away,
        };
        View { turn, ..self }
    }
}

/// The view for a tattoo place, like `Arms / Elbow, left`.
fn tattoo(place: &str) -> View {
    let (part, spot) = place.split_once(STEP).unwrap_or((place, ""));
    let low = ["Ankle", "Foot"].iter().any(|w| spot.starts_with(w));
    let view = match part {
        "Arms" => ARMS,
        "Hands" => HANDS,
        "Torso" if spot.starts_with("Butt") => View { turn: PI, ..WAIST },
        "Torso" => CHEST,
        "Back" => BACK,
        "Neck" => NAPE,
        "Face" => FACE,
        "Head" => SCALP,
        "Legs" if low => ANKLES,
        "Legs" => LEGS,
        _ if spot.starts_with("Lower body") => LEGS,
        _ if spot.starts_with("Upper body") => JACKET,
        _ => WHOLE,
    };
    // On the chest, a whole turn to the side would hide what is on the other half.
    match part {
        "Torso" if view.turn == 0.0 && !spot.starts_with("Ribs") && !spot.starts_with("Hip") => {
            let v = view.on_the_side_of(spot);
            View { turn: v.turn.clamp(-BIT, BIT), ..v }
        }
        _ => view.on_the_side_of(spot),
    }
}

fn of(p: &Place) -> View {
    let Place(shelf, name, _, slot) = p;
    let starts = |w: &str| name.starts_with(w);
    match shelf {
        Shelf::Tops => UPPER,
        Shelf::Outerwear if matches!(slot, Slot::Coat | Slot::Cape) => DRESS,
        Shelf::Outerwear => JACKET,
        Shelf::Bottoms => LEGS,
        Shelf::Dresses => DRESS,
        Shelf::Underwear => match slot {
            Slot::Bra => CHEST,
            Slot::Undies => WAIST,
            _ => JACKET,
        },
        Shelf::Footwear if *slot == Slot::Socks => ANKLES,
        Shelf::Footwear => SHOES,
        Shelf::Headwear => HEAD,
        Shelf::Hair if starts("Body hair") => match name.split_once(STEP).map_or("", |n| n.1) {
            n if n.starts_with("Chest") => CHEST,
            n if n.starts_with("Leg") => LEGS,
            n if n.starts_with("Armpit") => ARMS,
            _ => UPPER,
        },
        Shelf::Hair => HAIR,
        Shelf::Beards | Shelf::Eyewear | Shelf::Masks => FACE,
        Shelf::Tattoos => tattoo(name),
        Shelf::Jewelry => match *name {
            "Necklaces" => NECK,
            // Most watches are on the left wrist.
            "Watches" => View { turn: BIT, ..HANDS },
            "Left-wrist bracelets" => View { turn: SIDE, ..HANDS },
            "Bracelets" | "Rings" => HANDS,
            "Anklets" => ANKLES,
            "Body chains" => CHEST,
            "Grills" => MOUTH,
            "Earrings & piercings" | "Single piercings / Earlobes" => View { turn: BIT, ..FACE },
            n if says(n, "ear") => FACE.on_the_side_of(n),
            "Single piercings / Body" => WAIST,
            _ => FACE,
        },
        Shelf::Gloves => HANDS,
        Shelf::Bags if starts("Bag straps") => UPPER,
        Shelf::Bags => BACK,
        Shelf::Belts if starts("Ties") => NECK,
        Shelf::Belts if starts("Suspenders") => UPPER,
        Shelf::Belts => WAIST,
        Shelf::Makeup if starts("Body") => UPPER,
        Shelf::Makeup => FACE,
        Shelf::Nails if starts("Toe") => SHOES,
        Shelf::Nails => HANDS,
        Shelf::Armor => match *name {
            "Arm armor" => ARMS,
            "Leg armor" => LEGS,
            "Leg holsters" => THIGHS,
            _ => UPPER,
        },
        Shelf::Extras => match *name {
            "Badges" | "Tags" | "Patches" | "Pins" => CHEST,
            _ => WHOLE,
        },
    }
}

/// The view for a part of the body whose shape is changed.
pub fn of_area(area: Area) -> View {
    match area {
        Area::Chest => View { turn: BIT, ..CHEST },
        Area::Belly => View { turn: BIT, ..WAIST },
        Area::Hips => View { turn: PI - SIDE, ..view("Waist", -0.1, 1.5) },
        Area::Legs => LEGS,
        Area::Arms => ARMS,
        Area::Back => BACK,
    }
}

/// The view for a place, by its number in [`PLACES`].
pub fn of_place(place: usize) -> View {
    PLACES.get(place).map_or(WHOLE, of)
}

/// The view for a page: the one its places share, or the whole body.
pub fn of_places(mut places: impl Iterator<Item = usize>) -> View {
    let Some(first) = places.next().map(of_place) else { return WHOLE };
    let (mut same, mut near) = (true, true);
    for v in places.map(of_place) {
        same &= v == first;
        near &= v.name == first.name;
    }
    match (same, near) {
        (true, _) => first,
        // The same part from several sides: from the front, or from behind if that is where it is.
        (_, true) => TOUR.into_iter().find(|v| v.name == first.name).unwrap_or(View { turn: 0.0, ..first }),
        _ => WHOLE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(shelf: Shelf, name: &str) -> View {
        of(PLACES.iter().find(|p| p.0 == shelf && p.1 == name).unwrap())
    }

    #[test]
    fn the_camera_shows_the_part_a_piece_is_on() {
        assert_eq!(at(Shelf::Footwear, "Shoes"), SHOES);
        assert_eq!(at(Shelf::Bags, "Backpacks").turn, PI);
        assert_eq!(at(Shelf::Jewelry, "Necklaces").name, "Neck");
        assert_eq!(at(Shelf::Bottoms, "Pants").name, "Legs");
        assert_eq!(at(Shelf::Hair, "Body hair / Legs").name, "Legs");
        assert_eq!(at(Shelf::Nails, "Toenails").name, "Shoes");
        assert_eq!(at(Shelf::Belts, "Belt buckles").name, "Waist");
        // The one place where the mouth opens too: see the menu.
        assert_eq!(PLACES.iter().filter(|p| of(p) == MOUTH).map(|p| p.1).collect::<Vec<_>>(), ["Grills"]);
    }

    #[test]
    fn tattoos_are_seen_from_their_side() {
        let turn = |name| at(Shelf::Tattoos, name).turn;
        assert_eq!(turn("Arms / Shoulder, left"), SIDE);
        assert_eq!(turn("Arms / Shoulder, right"), -SIDE);
        assert_eq!(turn("Arms / Sleeve, both"), 0.0);
        assert_eq!(turn("Back / Back, center"), PI);
        assert!(turn("Back / Upper back, left") > 2.0 && turn("Back / Upper back, right") < -2.0);
        assert!(turn("Arms / Elbow, left back") > SIDE);
        assert_eq!(turn("Torso / Chest, left"), BIT);
        assert_eq!(turn("Torso / Ribs, right"), -SIDE);
        assert_eq!(turn("Neck / Neck, back"), PI);
        assert_eq!(turn("Head / Head, full"), PI);
        assert_eq!(turn("Torso / Butt, right").abs(), PI - BIT);
        assert_eq!(turn("Legs / Upper leg, both, back"), PI);
        assert_eq!(at(Shelf::Tattoos, "Legs / Foot, left").name, "Ankles");
        assert_eq!(at(Shelf::Tattoos, "Whole body / Lower body").name, "Legs");
    }

    #[test]
    fn every_view_is_one_the_camera_can_take() {
        for (i, p) in PLACES.iter().enumerate() {
            let v = of_place(i);
            let nearest = if v.name == MOUTH.name { 0.45 } else { 0.7 };
            assert!((nearest..=3.0).contains(&v.distance) && (-0.9..=0.8).contains(&v.height) && v.turn.abs() <= PI, "{}", p.1);
        }
    }

    #[test]
    fn a_page_shows_what_its_places_share() {
        let places = |f: fn(&Place) -> bool| of_places(PLACES.iter().enumerate().filter(move |p| f(p.1)).map(|p| p.0));
        assert_eq!(places(|p| p.0 == Shelf::Tops), UPPER);
        assert_eq!(places(|p| p.1.starts_with("Arms / ")).name, "Arms");
        assert_eq!(places(|p| p.1.starts_with("Arms / ")).turn, 0.0);
        assert_eq!(places(|p| p.1.starts_with("Back / ")).turn, PI);
        assert_eq!(places(|p| p.0 == Shelf::Tattoos), WHOLE);
        assert_eq!(of_places(core::iter::empty()), WHOLE);
    }

    #[test]
    fn tab_goes_around() {
        let mut v = WHOLE;
        for _ in TOUR {
            v = next(v.name, false);
        }
        assert_eq!(v, WHOLE);
        assert_eq!(next("Whole body", true), BACK);
        assert_eq!(next("Arms", false), WHOLE);
        // No name twice, or Tab would get stuck between them.
        assert!(TOUR.iter().enumerate().all(|(i, a)| TOUR[i + 1..].iter().all(|b| a.name != b.name)));
    }
}
