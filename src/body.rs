//! The shape of the player's body: how heavy and how strong it is, and each part of it on its own.
//! The game has a control for each of these in the skeleton of every person. The mod sets them on top
//! of what the character has from the start, and sets them again when the game puts them back.
//!
//! What the controls are and where the game has them is from Kerosene (MIT), which has it from the
//! Modmee Character Editor, KLVS and Z-ROX, and from KucaMeow's Appearance Menu (GPL-3.0-or-later,
//! https://github.com/viper-mods/mod-appearance-menu). The game's code is compared with the expected
//! bytes before any of it is called.
//!
//! The mod's store holds `body.<character>`, the sliders that were moved, and `own.<character>`, what
//! the controls were before that.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;

use viper::{Game, Model};
use viper_rt::link::game_addr;

use crate::catalog::{self, Mem};
use crate::{dress, keeper, people};

/// Which part of the body it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area {
    Chest,
    Belly,
    Hips,
    Legs,
    Arms,
    Back,
}

impl Area {
    pub const ALL: [Area; 6] = [Area::Chest, Area::Belly, Area::Hips, Area::Legs, Area::Arms, Area::Back];

    pub const fn name(self) -> &'static str {
        match self {
            Area::Chest => "Chest",
            Area::Belly => "Belly & waist",
            Area::Hips => "Hips & butt",
            Area::Legs => "Legs",
            Area::Arms => "Arms & shoulders",
            Area::Back => "Back & neck",
        }
    }
}

/// What moves a control besides its own slider.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum With {
    Nothing,
    Weight,
    Muscle,
}

/// One control: the numbers the game has for more and for less of it.
pub struct Part {
    pub name: &'static str,
    pub area: Area,
    more: u32,
    less: u32,
    with: With,
}

const fn part(name: &'static str, area: Area, more: u32, less: u32, with: With) -> Part {
    Part { name, area, more, less, with }
}

use Area::{Arms, Back, Belly, Chest, Hips, Legs};
use With::{Muscle, Nothing, Weight};

pub const PARTS: [Part; 36] = [
    part("Chest fat", Chest, 0xFBC1_8785, 0x4716_4EB7, Weight),
    part("Chest muscle", Chest, 0xF8CA_1901, 0xDBA5_F186, Muscle),
    part("Chest height", Chest, 0xA064_C82B, 0x9B89_A2B0, Nothing),
    part("Bust size", Chest, 0x377B_0101, 0x48F9_0678, Nothing),
    part("Bust height", Chest, 0xF9BC_636E, 0x12B6_DD5F, Nothing),
    part("Bust spacing", Chest, 0xB3E7_142F, 0x36C8_00C8, Nothing),
    part("Bust roundness", Chest, 0x8A7D_0C78, 0xB2EF_CB7F, Nothing),
    part("Cleavage", Chest, 0xF9DC_7B4C, 0xC771_7EDF, Nothing),
    part("Belly fat", Belly, 0xEFC8_58C0, 0x74A5_940E, Weight),
    part("Belly muscle", Belly, 0x860A_629A, 0x561A_14CC, Muscle),
    part("Belly roundness", Belly, 0xA1AE_DE2A, 0, Nothing),
    part("Love handles", Belly, 0xB0C8_1E7F, 0x9FFE_C641, Weight),
    part("Side muscle", Belly, 0x3F08_8CD7, 0x0CCC_E700, Muscle),
    part("Hip width", Hips, 0x6C83_D62B, 0x5FEE_9DBE, Nothing),
    part("Hip height", Hips, 0xA64A_2B22, 0xEE16_A69C, Nothing),
    part("Hip fat", Hips, 0x0978_BF99, 0x596B_89F1, Weight),
    part("Hip muscle", Hips, 0xFC1A_AED3, 0xD480_A9EE, Muscle),
    part("Butt size", Hips, 0x5A50_2AE2, 0xCCD0_4271, Nothing),
    part("Butt fat", Hips, 0xB65F_7951, 0x1D70_BFC2, Weight),
    part("Butt muscle", Hips, 0x2267_FEEB, 0xC9A0_21C1, Muscle),
    part("Thigh fat", Legs, 0x525A_6395, 0x7636_CA63, Weight),
    part("Thigh muscle", Legs, 0x9E37_DC2E, 0xEE5E_FE7C, Muscle),
    part("Calf fat", Legs, 0x4C92_B04A, 0xB392_5C52, Weight),
    part("Calf muscle", Legs, 0x798A_A11F, 0xE678_1BB4, Muscle),
    part("Shoulder fat", Arms, 0x6D82_64CA, 0xFB03_9566, Weight),
    part("Shoulder muscle", Arms, 0xAB82_DA7B, 0xD986_861D, Muscle),
    part("Upper arm fat", Arms, 0xC8A4_1369, 0x5A70_29E5, Weight),
    part("Upper arm muscle", Arms, 0x3765_7A6B, 0x7C25_E2B8, Muscle),
    part("Biceps", Arms, 0xC0FD_5915, 0x6DB5_E9A1, Muscle),
    part("Triceps", Arms, 0xA981_E727, 0x0D3E_1127, Muscle),
    part("Forearm fat", Arms, 0x7E5F_130B, 0x49C5_AC98, Weight),
    part("Forearm muscle", Arms, 0x33C4_E1EA, 0xA4B7_8DE6, Muscle),
    part("Back fat", Back, 0x722B_3991, 0xE794_22CF, Weight),
    part("Back muscle", Back, 0x083E_8443, 0x54E5_2E85, Muscle),
    part("Neck fat", Back, 0x3346_33C1, 0xEFC4_DBFF, Weight),
    part("Neck muscle", Back, 0x97D1_11CF, 0x260C_5EFD, Muscle),
];

/// Why there is nothing to shape: always so for some people, and now and then for Jason and Lucia.
pub const NO_BODY: &str = "This character's body can't be changed.";

/// The two sliders for all of the body come after those of the parts.
pub const WEIGHT: usize = PARTS.len();
pub const MUSCLE: usize = WEIGHT + 1;
const SLIDERS: usize = MUSCLE + 1;
/// A slider goes from less to more by this much each way, in steps.
pub const MOST: i8 = 100;
const STEP: i8 = 5;
/// What a control can be at all; 1 is as much as the game itself uses.
const LEAST_VALUE: f32 = -0.5;
const MOST_VALUE: f32 = 1.5;

pub fn slider_name(i: usize) -> &'static str {
    match i {
        WEIGHT => "Weight",
        MUSCLE => "Muscle",
        _ => PARTS[i].name,
    }
}

/// Ready-made bodies: `(name, what is moved)`.
const TYPES: [(&str, &[(&str, i8)]); 8] = [
    ("Your own", &[]),
    ("Skinny", &[("Weight", -60), ("Muscle", -20)]),
    ("Fit", &[("Weight", -25), ("Muscle", 35), ("Belly muscle", 25)]),
    ("Strong", &[("Weight", -10), ("Muscle", 70), ("Shoulder muscle", 20), ("Chest muscle", 15)]),
    ("Huge", &[("Weight", 20), ("Muscle", 100), ("Shoulder muscle", 40), ("Back muscle", 40), ("Neck muscle", 20)]),
    ("Curvy", &[("Hip width", 45), ("Hip fat", 35), ("Butt size", 40), ("Thigh fat", 30), ("Bust size", 40), ("Belly fat", -20)]),
    ("Chubby", &[("Weight", 45)]),
    ("Heavy", &[("Weight", 100), ("Belly roundness", 40)]),
];
const MIXED: &str = "Your mix";

/// Where every slider is, from −100 to 100. 0 is how the character is by themselves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape([i8; SLIDERS]);

impl Default for Shape {
    fn default() -> Self {
        Shape([0; SLIDERS])
    }
}

impl Shape {
    pub fn at(&self, slider: usize) -> i8 {
        self.0[slider]
    }

    pub fn is_own(&self) -> bool {
        self.0.iter().all(|v| *v == 0)
    }

    /// How many sliders of a part of the body were moved.
    pub fn moved(&self, area: Area) -> usize {
        PARTS.iter().zip(self.0).filter(|(p, v)| p.area == area && *v != 0).count()
    }

    fn turned(mut self, slider: usize, more: bool) -> Self {
        let v = &mut self.0[slider];
        *v = (*v + if more { STEP } else { -STEP }).clamp(-MOST, MOST);
        self
    }

    fn of_type(moved: &[(&str, i8)]) -> Self {
        let mut s = Shape::default();
        for (name, v) in moved {
            if let Some(i) = (0..SLIDERS).find(|i| slider_name(*i) == *name) {
                s.0[i] = *v;
            }
        }
        s
    }

    fn type_at(&self) -> Option<usize> {
        TYPES.iter().position(|t| Shape::of_type(t.1) == *self)
    }

    /// What this body is called.
    pub fn type_name(&self) -> &'static str {
        self.type_at().map_or(MIXED, |i| TYPES[i].0)
    }

    /// The ready-made body after this one, or before it.
    fn next_type(&self, right: bool) -> Self {
        let n = TYPES.len();
        let at = self.type_at().map_or(if right { 0 } else { n - 1 }, |i| (i + if right { 1 } else { n - 1 }) % n);
        Shape::of_type(TYPES[at].1)
    }

    fn write(&self) -> String {
        let key = |i: usize| match i {
            WEIGHT => "weight".into(),
            MUSCLE => "muscle".into(),
            _ => format!("{:08X}", PARTS[i].more),
        };
        let all: Vec<String> = self.0.iter().enumerate().filter(|v| *v.1 != 0).map(|(i, v)| format!("{}:{v}", key(i))).collect();
        all.join(",")
    }

    fn read(text: &str) -> Self {
        let mut s = Shape::default();
        for (key, v) in text.split(',').filter_map(|p| p.trim().split_once(':')) {
            let at = match key {
                "weight" => Some(WEIGHT),
                "muscle" => Some(MUSCLE),
                _ => u32::from_str_radix(key, 16).ok().and_then(|id| PARTS.iter().position(|p| p.more == id)),
            };
            if let (Some(i), Ok(v)) = (at, v.trim().parse::<i8>()) {
                s.0[i] = v.clamp(-MOST, MOST);
            }
        }
        s
    }

    /// What each control has to be so that this comes on top of the character's `own`. `has` says
    /// which controls the body has.
    fn wanted(&self, own: &BTreeMap<u32, f32>, has: impl Fn(u32) -> bool) -> BTreeMap<u32, f32> {
        let mut out = BTreeMap::new();
        for (i, p) in PARTS.iter().enumerate().filter(|(_, p)| has(p.more)) {
            let with = match p.with {
                Nothing => 0,
                Weight => self.0[WEIGHT],
                Muscle => self.0[MUSCLE],
            };
            let v = (i32::from(self.0[i]) + i32::from(with)) as f32 / 100.0;
            if v == 0.0 {
                continue;
            }
            let on_top = |id: u32, v: f32| (own.get(&id).copied().unwrap_or(0.0) + v).clamp(LEAST_VALUE, MOST_VALUE);
            // Less of it is a control of its own on most parts.
            let two = p.less != 0 && has(p.less);
            out.insert(p.more, on_top(p.more, if two { v.max(0.0) } else { v }));
            if two {
                out.insert(p.less, on_top(p.less, (-v).max(0.0)));
            }
        }
        out
    }
}

fn write_own(own: &BTreeMap<u32, f32>) -> String {
    own.iter().map(|(id, v)| format!("{id:08X}:{v}")).collect::<Vec<_>>().join(",")
}

fn read_own(text: &str) -> BTreeMap<u32, f32> {
    let one = |p: &str| {
        let (id, v) = p.trim().split_once(':')?;
        Some((u32::from_str_radix(id, 16).ok()?, v.parse().ok().filter(|v: &f32| v.is_finite())?))
    };
    text.split(',').filter_map(one).map(|(id, v)| (id, v.clamp(LEAST_VALUE, MOST_VALUE))).collect()
}

// --- The game ---------------------------------------------------------------------------------------

/// `(u32 id) -> the parts a body is made of`, by the id the ped has for it.
const PARTS_OF: (u32, [u8; 16]) =
    (0x04D9_FA40, [0x48, 0x83, 0xEC, 0x28, 0xE8, 0x17, 0x00, 0x00, 0x00, 0x48, 0x85, 0xC0, 0x74, 0x09, 0x48, 0x8B]);
/// `(controls, u32 which, f32 value)`: sets a control.
const SET: (u32, [u8; 16]) =
    (0x04F9_5310, [0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54, 0x56, 0x57, 0x55, 0x53, 0x48, 0x83, 0xEC, 0x58]);
/// Where the game itself reads which part is which, and what it reads: `movzx ecx, [address]`.
const USES: [(u32, [u8; 20]); 3] = [
    (0x0006_D6C5, [0x0F, 0xB6, 0x0D, 0x4C, 0x64, 0xB5, 0x0A, 0x01, 0xC9, 0x48, 0x8D, 0x0C, 0x49, 0x8A, 0x54, 0x08, 0x18, 0x80, 0xFA, 0x1E]),
    (0x0046_EF37, [0x0F, 0xB6, 0x0D, 0xAA, 0xB0, 0x53, 0x09, 0x01, 0xC9, 0x48, 0x8D, 0x0C, 0x49, 0x8A, 0x54, 0x08, 0x18, 0x80, 0xFA, 0x1E]),
    (0x00B4_96BD, [0x0F, 0xB6, 0x0D, 0x6C, 0x48, 0xE1, 0x09, 0x0F, 0xB6, 0x8C, 0x08, 0xC0, 0x00, 0x00, 0x00, 0x48, 0x81, 0xF9, 0xFF, 0x00]),
];

/// The address a `movzx ecx, [address]` at `rva` reads.
const fn read_by(rva: u32, code: &[u8; 20]) -> u32 {
    let far = i32::from_le_bytes([code[3], code[4], code[5], code[6]]);
    (rva + 7).wrapping_add_signed(far)
}

/// The kinds of parts on the way to the controls.
const KINDS: [u32; 3] = [read_by(USES[0].0, &USES[0].1), read_by(USES[1].0, &USES[1].1), read_by(USES[2].0, &USES[2].1)];

/// What a control for the body is called in the list of all that moves on a skeleton.
const OF_BODY: u32 = 0x2DEE_FADD;
/// A list longer than this isn't one.
const MOST_CONTROLS: usize = 50_000;

mod at {
    /// The id of a ped's parts.
    pub const PED_ID: usize = 0x9C;
    /// Six places where a part of a kind may be, and the parts.
    pub const PLACES: usize = 0x18;
    pub const PARTS: usize = 0xA0;
    pub const NOWHERE: u8 = 0x1E;
    pub const SKELETON: usize = 8;
    pub const HOLDER: usize = 0x18;
    pub const HELD: usize = 0x10;
    pub const HELD_AT: usize = 0xC0;
    /// The controls: a list of `{which, whose, .., u16 place}`, how many, and the values.
    pub const LIST: usize = 0x20;
    pub const COUNT: usize = 0x50;
    pub const VALUES: usize = 0x68;
    pub const SIZE: usize = 12;
}

fn supported() -> bool {
    [PARTS_OF, SET].iter().all(|(rva, want)| catalog::code_is(*rva, want)) && USES.iter().all(|(rva, want)| catalog::code_is(*rva, want))
}

/// A part of a kind.
fn part_of(m: &mut Mem, all: usize, kind: u8) -> Option<usize> {
    for i in 0..6 {
        let place = m.get::<u8>(all + at::PLACES + usize::from(kind) * 6 + i)?;
        if place != at::NOWHERE {
            return m.get::<usize>(all + at::PARTS + usize::from(place) * 8).filter(|p| *p != 0);
        }
    }
    None
}

/// The controls of a ped.
fn controls_of(m: &mut Mem, ped: usize) -> Option<usize> {
    let id = m.get::<u32>(ped + at::PED_ID).filter(|id| *id != 0)?;
    // SAFETY: the function's first bytes were checked; it only looks the id up.
    let f: extern "C" fn(u32) -> usize = unsafe { core::mem::transmute(game_addr(PARTS_OF.0)) };
    let all = f(id);
    let [first, second, third] = [0, 1, 2].map(|i| m.get::<u8>(game_addr(KINDS[i])));
    let of_first = part_of(m, all, first?)?;
    let skeleton = m.get::<usize>(of_first + at::SKELETON).filter(|p| *p != 0)?;
    let of_second = part_of(m, skeleton, second?)?;
    let holder = m.get::<usize>(of_second + at::HOLDER).filter(|p| *p != 0)?;
    let place = m.get::<u8>(holder + at::HELD_AT + usize::from(third?)).filter(|i| *i != 0xFF)?;
    m.get::<usize>(holder + at::HELD + usize::from(place) * 8).filter(|p| *p != 0)
}

/// The controls of a body, and where the value of each one is.
#[derive(Clone, Debug, Default, PartialEq)]
struct Controls {
    /// The game's list this was read from.
    from: (usize, usize, u32),
    places: BTreeMap<u32, u16>,
}

impl Controls {
    /// Reads the list if it isn't the one that was read before.
    fn read(&mut self, m: &mut Mem, controls: usize) -> bool {
        let (list, n) = (m.get::<usize>(controls + at::LIST).unwrap_or(0), m.get::<u32>(controls + at::COUNT).unwrap_or(0));
        let from = (controls, list, n);
        if self.from == from {
            return false;
        }
        *self = Controls { from, places: BTreeMap::new() };
        if list == 0 || n as usize > MOST_CONTROLS {
            return true;
        }
        for i in 0..n as usize {
            let Some([which, whose, place]) = m.get::<[u32; 3]>(list + i * at::SIZE) else { break };
            if whose == OF_BODY && PARTS.iter().any(|p| p.more == which || p.less == which) {
                self.places.insert(which, (place >> 16) as u16);
            }
        }
        true
    }

    fn value(&self, m: &mut Mem, which: u32) -> Option<f32> {
        let values = m.get::<usize>(self.from.0 + at::VALUES).filter(|p| *p != 0)?;
        m.get::<f32>(values + usize::from(*self.places.get(&which)?) * 4).filter(|v| v.is_finite())
    }

    /// Sets a control of this body.
    fn set(&self, which: u32, value: f32) {
        // SAFETY: the function's first bytes were checked, and the body has this control.
        let f: extern "C" fn(usize, u32, f32) = unsafe { core::mem::transmute(game_addr(SET.0)) };
        f(self.from.0, which, value);
    }

    fn sliders(&self) -> u64 {
        PARTS.iter().enumerate().filter(|(_, p)| self.places.contains_key(&p.more)).fold(0, |all, (i, _)| all | 1 << i)
    }
}

/// A control the game sets back more often than this in that time is one it moves by itself. Holding it
/// would make the body twitch.
const FIGHTS: u32 = 45;
const FIGHT_MS: u64 = 3_000;
/// Another mod that shapes bodies gives way in the same manner, so a control is tried again after a while,
/// this often in all.
const AGAIN_MS: u64 = 5_000;
const ROUNDS: u32 = 3;
/// How long a control has to be the character's own again before nobody looks after it any more.
const BACK_MS: u64 = 1_000;
/// How long after the last change it is written down.
const SAVE_MS: u64 = 1_000;

/// A control that was moved on this body.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Held {
    /// How often it was set lately, and since when.
    sets: u32,
    since: u64,
    /// How often it was left to whoever sets it back, and when that was if it is left now.
    rounds: u32,
    left: Option<u64>,
    /// Since when it is as it should be.
    right: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Next {
    Nothing,
    Set,
    /// It is somebody else's for now.
    Leave,
    /// It is the character's own again, for good.
    Forget,
}

impl Held {
    /// What to do about it. `right`: it is as it should be. `moved`: a slider moves it, or else it has to
    /// become the character's own again.
    fn step(&mut self, now: u64, right: bool, moved: bool) -> Next {
        if right {
            let since = *self.right.get_or_insert(now);
            return if !moved && now >= since + BACK_MS { Next::Forget } else { Next::Nothing };
        }
        self.right = None;
        if let Some(left) = self.left {
            if self.rounds >= ROUNDS {
                return if moved { Next::Nothing } else { Next::Forget };
            }
            if now < left + AGAIN_MS {
                return Next::Nothing;
            }
            self.left = None;
            (self.sets, self.since) = (0, now);
        }
        if now > self.since + FIGHT_MS {
            (self.sets, self.since) = (0, now);
        }
        self.sets += 1;
        if self.sets > FIGHTS {
            self.left = Some(now);
            self.rounds += 1;
            return Next::Leave;
        }
        Next::Set
    }
}

#[derive(Default)]
struct State {
    shapes: Vec<(Model, Shape)>,
    own: Vec<(Model, BTreeMap<u32, f32>)>,
    /// Whether the game's code is what is expected here.
    works: Option<bool>,
    /// The game closed the last time a body was changed: not before the player moves a slider again.
    waits: bool,
    tried: bool,
    /// The body all that follows is about.
    body: Option<(Model, usize)>,
    controls: Controls,
    /// What the controls should be, unless something changed since.
    want: Option<BTreeMap<u32, f32>>,
    /// The controls that were moved, until they are the character's own again.
    held: BTreeMap<u32, Held>,
    /// What isn't written down yet, and since when.
    unsaved: Option<(Model, u64)>,
}

/// What the menu shows of a body.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Seen {
    pub shape: Shape,
    /// The sliders that do something on this body.
    pub sliders: u64,
}

/// Clones share one state.
#[derive(Clone, Default)]
pub struct Body(Rc<RefCell<State>>);

const BODY: &str = "body.";
const OWN: &str = "own.";

fn key_of(start: &str, model: Model) -> String {
    format!("{start}{:016X}", model.hash())
}

/// Whose it is, by what the store gives of such a key: the start that it looked for is left out.
fn whose(key: &str) -> Option<Model> {
    u64::from_str_radix(key, 16).ok().map(Model::from_hash)
}

impl State {
    fn shape(&self, model: Model) -> Shape {
        self.shapes.iter().find(|s| s.0 == model).map_or_else(Shape::default, |s| s.1)
    }

    /// Finds the controls of the player's body. `false` if there are none.
    fn find(&mut self, g: &Game<'_>, m: &mut Mem) -> bool {
        if !*self.works.get_or_insert_with(supported) {
            return false;
        }
        let Some((model, ped)) = g.player().ok().and_then(|p| Some((p.model().ok()?, p.entity().address()))) else { return false };
        if self.body != Some((model, ped)) {
            // Another body. What was set on the one before is gone with it.
            self.body = Some((model, ped));
            self.controls = Controls::default();
            (self.held, self.want) = Default::default();
        }
        if !dress::may_dress(model) {
            return false;
        }
        let Some(controls) = controls_of(m, ped) else { return false };
        if self.controls.read(m, controls) {
            // The same body, built again. It keeps what was set.
            self.afresh();
        }
        !self.controls.places.is_empty()
    }

    /// Everything is worked out and tried again.
    fn afresh(&mut self) {
        self.want = None;
        self.held.values_mut().for_each(|h| *h = Held::default());
    }

    /// Sets the controls of the player's body where they are not right.
    fn hold(&mut self, g: &Game<'_>, now: u64) {
        let Some((model, _)) = self.body else { return };
        let shape = self.shape(model);
        if self.waits || shape.is_own() && self.held.is_empty() {
            return;
        }
        let mut m = Mem::default();
        if !self.find(g, &mut m) || self.body.is_none_or(|b| b.0 != model) {
            return;
        }
        let at = match self.own.iter().position(|o| o.0 == model) {
            Some(at) => at,
            None => {
                // Nothing of this body was changed yet.
                let own: BTreeMap<u32, f32> = self.controls.places.keys().filter_map(|id| Some((*id, self.controls.value(&mut m, *id)?))).collect();
                if own.is_empty() {
                    return;
                }
                let own = read_own(&write_own(&own));
                let _ = g.store().set(&key_of(OWN, model), write_own(&own));
                viper::log!("the own body of {}: {} controls, {}", people::name_of(model), own.len(), write_own(&own));
                self.own.push((model, own));
                self.own.len() - 1
            }
        };
        if !core::mem::replace(&mut self.tried, true) {
            keeper::BODY.run(g, || true);
        }
        let own = &self.own[at].1;
        let controls = &self.controls;
        let held = &mut self.held;
        let want = self.want.get_or_insert_with(|| {
            let want = shape.wanted(own, |id| controls.places.contains_key(&id));
            want.keys().for_each(|id| _ = held.entry(*id).or_default());
            want
        });
        held.retain(|id, h| {
            let (moved, value) = match want.get(id) {
                Some(v) => (true, *v),
                None => (false, own.get(id).copied().unwrap_or(0.0)),
            };
            // A body can lose a control when it is built again.
            let Some(is) = controls.value(&mut m, *id) else { return moved };
            match h.step(now, (is - value).abs() <= 1e-4, moved) {
                Next::Nothing => true,
                Next::Set => {
                    controls.set(*id, value);
                    true
                }
                Next::Leave => {
                    viper::log!("something else keeps setting control {id:08X} of the body: {is} for {value}; leaving it ({})", h.rounds);
                    true
                }
                Next::Forget => false,
            }
        });
    }

    fn save(&mut self, g: &Game<'_>, model: Model) {
        let (shape, store) = (self.shape(model), g.store());
        let key = key_of(BODY, model);
        if shape.is_own() {
            store.remove(&key);
        } else {
            let _ = store.set(&key, shape.write());
        }
        let _ = store.save();
    }
}

impl Body {
    /// Reads what was kept. Call it once, when the player is in the game.
    pub fn start(&self, g: &Game<'_>) {
        let store = g.store();
        let mut s = self.0.borrow_mut();
        s.shapes = store.with_prefix(BODY).iter().filter_map(|(k, v)| Some((whose(k)?, Shape::read(v)))).filter(|s| !s.1.is_own()).collect();
        s.own = store.with_prefix(OWN).iter().filter_map(|(k, v)| Some((whose(k)?, read_own(v)))).filter(|o| !o.1.is_empty()).collect();
        if keeper::BODY.has_failed(g) && !s.shapes.is_empty() {
            s.waits = true;
            dress::tell(g, "the game closed when your body was shaped, so it is as before now. It is back once you move a slider");
        }
    }

    /// Keeps the player's body in shape. Call it on every tick.
    pub fn tick(&self, g: &Game<'_>) {
        let mut s = self.0.borrow_mut();
        if s.shapes.is_empty() && s.held.is_empty() && s.unsaved.is_none() {
            return;
        }
        let now = g.now_ms();
        if let Some((model, _)) = s.unsaved.filter(|u| now >= u.1 + SAVE_MS) {
            s.unsaved = None;
            s.save(g, model);
        }
        match g.player().ok().and_then(|p| Some((p.model().ok()?, p.entity().address()))) {
            Some(body) if s.body != Some(body) => {
                s.body = Some(body);
                s.controls = Controls::default();
                (s.held, s.want) = Default::default();
            }
            Some(_) => {}
            None => return,
        }
        s.hold(g, now);
    }

    /// What the menu shows for the player's body, or why there is nothing to show.
    pub fn seen(&self, g: &Game<'_>) -> Result<Seen, &'static str> {
        let mut s = self.0.borrow_mut();
        let found = s.find(g, &mut Mem::default());
        if s.works == Some(false) {
            return Err("This version of the game isn't known yet, or another mod changes bodies already.");
        }
        let Some((model, _)) = s.body.filter(|_| found) else { return Err(NO_BODY) };
        Ok(Seen { shape: s.shape(model), sliders: s.controls.sliders() })
    }

    fn change(&self, g: &Game<'_>, change: impl FnOnce(Shape) -> Shape) {
        let mut s = self.0.borrow_mut();
        let Some((model, _)) = s.body else { return };
        let shape = change(s.shape(model));
        s.shapes.retain(|x| x.0 != model);
        if !shape.is_own() {
            s.shapes.push((model, shape));
        }
        s.waits = false;
        // What the game took back is tried again.
        s.afresh();
        s.unsaved = Some((model, g.now_ms()));
    }

    /// Moves a slider by one step.
    pub fn turn(&self, g: &Game<'_>, slider: usize, more: bool) {
        self.change(g, |s| s.turned(slider, more));
    }

    /// Puts a slider back to how the character is.
    pub fn clear(&self, g: &Game<'_>, slider: usize) {
        self.change(g, |mut s| {
            s.0[slider] = 0;
            s
        });
    }

    /// The next ready-made body.
    pub fn next_type(&self, g: &Game<'_>, right: bool) {
        self.change(g, |s| s.next_type(right));
    }

    /// The character's own body again.
    pub fn reset(&self, g: &Game<'_>) {
        self.change(g, |_| Shape::default());
    }

    /// The controls of the player's body as they are now, for the log of a test.
    #[cfg(feature = "watch")]
    pub fn values(&self, g: &Game<'_>) -> Vec<(u32, f32)> {
        let (mut s, mut m) = (self.0.borrow_mut(), Mem::default());
        if !s.find(g, &mut m) {
            return Vec::new();
        }
        s.controls.places.keys().filter_map(|id| Some((*id, s.controls.value(&mut m, *id)?))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slider(name: &str) -> usize {
        (0..SLIDERS).find(|i| slider_name(*i) == name).unwrap()
    }

    #[test]
    fn the_parts_are_where_the_game_reads_them() {
        assert_eq!(KINDS, [0x0ABC_3B18, 0x099A_9FE8, 0x0A95_DF30]);
    }

    #[test]
    fn every_control_is_there_once_and_has_a_name() {
        let mut ids: Vec<u32> = PARTS.iter().flat_map(|p| [p.more, p.less]).filter(|id| *id != 0).collect();
        let n = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!((ids.len(), n), (71, 71));
        let mut names: Vec<&str> = (0..SLIDERS).map(slider_name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), SLIDERS);
        assert!(Area::ALL.iter().all(|a| (2..=11).contains(&PARTS.iter().filter(|p| p.area == *a).count())));
        for (name, moved) in TYPES {
            assert!(moved.iter().all(|m| names.contains(&m.0) && m.1 % STEP == 0), "{name}");
        }
    }

    #[test]
    fn a_body_is_read_as_it_was_written() {
        for (name, moved) in TYPES {
            let s = Shape::of_type(moved);
            assert_eq!((Shape::read(&s.write()), s.type_name()), (s, name));
        }
        assert_eq!(Shape::read("weight:20, 377B0101:-15,nonsense:4,F8CA1901:127,muscle:x").write(), "F8CA1901:100,377B0101:-15,weight:20");
        assert!(Shape::read("").is_own());
        let own = BTreeMap::from([(0x377B_0101, 0.123_456_7), (0x48F9_0678, -0.25)]);
        assert_eq!(read_own(&write_own(&own)), own);
    }

    /// Until 0.6.1 no body was in shape again after the game had been closed.
    #[test]
    fn a_body_is_found_again_after_a_restart() {
        let who = Model::from_hash(0xFBF1_DAE4_1545_B75D);
        for start in [BODY, OWN] {
            // What `Store::with_prefix` gives of it.
            assert_eq!(whose(key_of(start, who).strip_prefix(start).unwrap()), Some(who));
        }
    }

    #[test]
    fn the_ready_made_bodies_come_one_after_the_other() {
        let mut s = Shape::default();
        for t in TYPES.iter().skip(1).chain([&TYPES[0]]) {
            s = s.next_type(true);
            assert_eq!(s.type_name(), t.0);
        }
        assert_eq!(s.next_type(false).type_name(), TYPES[TYPES.len() - 1].0);
        let mixed = Shape::default().turned(slider("Biceps"), true);
        assert_eq!((mixed.type_name(), mixed.next_type(true).is_own(), mixed.moved(Area::Arms), mixed.moved(Area::Legs)), (MIXED, true, 1, 0));
    }

    #[test]
    fn what_was_moved_is_set_until_it_is_the_own_again() {
        let mut h = Held::default();
        // One call isn't always enough.
        assert_eq!([0, 16, 32].map(|t| h.step(t, false, false)), [Next::Set; 3]);
        assert_eq!([48, 1_000, 1_048].map(|t| h.step(t, true, false)), [Next::Nothing, Next::Nothing, Next::Forget]);
        // What a slider moves is looked after for good.
        let mut h = Held::default();
        assert_eq!([0, 5_000, 90_000].map(|t| h.step(t, true, true)), [Next::Nothing; 3]);
        assert_eq!(h.step(90_016, false, true), Next::Set);
    }

    #[test]
    fn a_fight_with_another_mod_is_left_and_tried_again_a_few_times() {
        let mut h = Held::default();
        let all: Vec<(u64, Next)> = (0..2_000).map(|t| t * 16).map(|t| (t, h.step(t, false, true))).filter(|s| s.1 == Next::Leave).collect();
        assert_eq!(all, [(720, Next::Leave), (6_448, Next::Leave), (12_176, Next::Leave)]);
        assert_eq!((h.step(60_000, false, true), h.step(60_000, false, false)), (Next::Nothing, Next::Forget));
    }

    #[test]
    fn a_slider_stops_at_its_ends() {
        let mut s = Shape::default();
        (0..50).for_each(|_| s = s.turned(WEIGHT, true));
        assert_eq!(s.at(WEIGHT), 100);
        (0..50).for_each(|_| s = s.turned(WEIGHT, false));
        assert_eq!(s.at(WEIGHT), -100);
        (0..20).for_each(|_| s = s.turned(WEIGHT, true));
        assert!(s.is_own());
    }

    #[test]
    fn it_goes_on_top_of_what_the_character_has() {
        let (more, less) = (0xEFC8_58C0, 0x74A5_940E);
        let own = BTreeMap::from([(more, 0.3), (less, 0.1)]);
        let near = |all: &BTreeMap<u32, f32>, id: u32, v: f32| assert!((all[&id] - v).abs() < 1e-5, "{all:?}");
        let fat = Shape::default().turned(slider("Belly fat"), true);
        let all = fat.wanted(&own, |_| true);
        assert_eq!(all.len(), 2);
        near(&all, more, 0.35);
        near(&all, less, 0.1);
        let all = Shape::of_type(&[("Belly fat", -40)]).wanted(&own, |_| true);
        near(&all, more, 0.3);
        near(&all, less, 0.5);
        // A body without a control for less of it, and one without any.
        near(&Shape::of_type(&[("Belly fat", -40)]).wanted(&own, |id| id == more), more, -0.1);
        assert!(fat.wanted(&own, |_| false).is_empty());
        // The slider for the whole body moves it too, and there is an end to it.
        let all = Shape::of_type(&[("Belly fat", 100), ("Weight", 100)]).wanted(&own, |_| true);
        near(&all, more, MOST_VALUE);
        assert!(all.contains_key(&0x7E5F_130B) && !all.contains_key(&0x33C4_E1EA));
        // What is moved both ways stays as it is.
        assert!(!Shape::of_type(&[("Belly fat", -20), ("Weight", 20)]).wanted(&own, |_| true).contains_key(&more));
    }
}
