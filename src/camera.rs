//! The camera that looks at the character while the menu is open.
//!
//! [`smooth`] moves the picture on every frame the game draws. Where that isn't possible, one of the
//! game's own script cameras does it, in steps: VIper runs about 30 times a second.

use alloc::rc::Rc;
use alloc::vec::Vec;
use core::cell::RefCell;
use core::f32::consts::PI;

use viper::camera::{Camera, CameraView};
use viper::query::Hits;
use viper::{EntityKind, Game, Vec3};
use viper_rt::math::{forward, heading_of, look_rotation, wrap_angle};
use viper_rt::sys;

use crate::inputs::Moves;
use crate::smooth::{self, Aim};
use crate::views::{View, WHOLE};

const FOV: f32 = 45.0;
/// The widest view, for when a wall keeps the camera from backing off.
const WIDE_FOV: f32 = 75.0;
const NEAREST: f32 = 0.45;
const FARTHEST: f32 = 6.5;
const LOWEST: f32 = -0.95;
const HIGHEST: f32 = 0.85;
/// How far the character stands from the middle of the picture, which puts them between the menu on
/// the left and the card on the right. And how far the camera is above what it looks at. Both are
/// parts of its distance.
const ASIDE: f32 = 0.06;
const ABOVE: f32 = 0.05;
/// Turning in radians, zooming in parts and moving in meters, each per second.
const TURN: f32 = 2.4;
const ZOOM: f32 = 1.2;
const RISE: f32 = 1.0;
/// How quickly it follows: on its own way to a new view, and while the player steers.
pub const EASY: f32 = 14.0;
pub const QUICK: f32 = 28.0;
/// The quickest it goes around the character, in radians per second: a picture that changes more
/// from one frame to the next looks like stuttering.
const SWING: f32 = 6.0;
/// It takes no longer steps than this, in seconds, however slow the game is.
const LONGEST_STEP: f32 = 0.1;
/// The nearest it goes to a wall, and to the character because of one.
const WALL_GAP: f32 = 0.2;
const WALL_NEAREST: f32 = 0.4;
/// With less room than this part of its distance even the widest view doesn't show enough, so it turns
/// to a side with more: the nearest of these that has enough, in radians. Any other has to have so many
/// times the room to be worth it.
const CRAMPED: f32 = 0.6;
const SIDES: [f32; 5] = [0.6, 1.2, 1.8, 2.4, PI];
const WORTH: f32 = 1.25;
/// A camera of the game this near to the character looks through their eyes: they have no head then.
const EYES: f32 = 0.5;
/// What keeps the camera from seeing the character. The game knows glass by a number of its own, and
/// VIper has no name for it.
const WALLS: Hits = Hits(Hits::MAP.0 | Hits::VEHICLES.0 | GLASS.0);
pub const GLASS: Hits = Hits(64);
/// A door is a loose thing to the game, like a chair or a cup. A thing is in the way if it is also there
/// this far above what the camera looks at and this far to a side of it, in meters.
const TALL: f32 = 0.5;
const WIDE: f32 = 0.3;
/// Something this near to the middle of the character is in their hands or on their back.
const CARRIED: f32 = 0.45;
/// So many ticks without a picture mean that the game doesn't draw through [`smooth`].
const MISSES: u32 = 8;
/// The way from the game's camera to a script camera and back.
const BLEND_MS: u32 = 250;
/// After this long the script camera has to be on.
const SHOWN_MS: u64 = 700;
/// The game may stop for a moment to say what is between the camera and the character. So the next
/// question waits this many times as long as the last answer took, within these limits (in
/// microseconds), and [`STILL`] times longer while the camera stays where it is.
const PATIENCE: u64 = 25;
const SOONEST: u64 = 60_000;
const LATEST: u64 = 600_000;
const STILL: u64 = 10;

/// The seconds between two times in microseconds, for one step of the camera.
pub fn seconds(from: u64, to: u64) -> f32 {
    (to.saturating_sub(from) as f32 * 1e-6).min(LONGEST_STEP)
}

/// `1 - e^-x`: how much of the way is done after `x`.
fn eased(x: f32) -> f32 {
    // e^(x/16) as a series, then to the 16th.
    let y = x.clamp(0.0, 16.0) / 16.0;
    let mut e = 1.0 + y * (1.0 + y / 2.0 * (1.0 + y / 3.0 * (1.0 + y / 4.0 * (1.0 + y / 5.0))));
    for _ in 0..4 {
        e *= e;
    }
    1.0 - 1.0 / e
}

/// What the player does with the camera: radians, meters and parts of the distance, each per second.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Steer {
    pub turn: f32,
    pub up: f32,
    pub zoom: f32,
}

impl Steer {
    const NONE: Steer = Steer { turn: 0.0, up: 0.0, zoom: 0.0 };

    fn of(m: Moves) -> Steer {
        Steer { turn: -m.turn * TURN, up: m.up * RISE, zoom: m.zoom * ZOOM }
    }
}

/// Where the camera is around the character.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    /// Where the character is.
    pub at: Vec3,
    /// The compass direction from the character to the camera. It isn't kept within a turn, so that
    /// going past a full turn doesn't swing back.
    pub angle: f32,
    pub height: f32,
    pub distance: f32,
    /// The farthest the walls allow.
    pub room: f32,
}

impl Default for Pose {
    fn default() -> Pose {
        Pose::NONE
    }
}

impl Pose {
    pub const NONE: Pose = Pose { at: Vec3::ZERO, angle: 0.0, height: WHOLE.height, distance: WHOLE.distance, room: FARTHEST };

    /// Where a camera of the game is around a character.
    pub fn of_camera(camera: Vec3, at: Vec3) -> Pose {
        let d = camera - at;
        let distance = Vec3::new(d.x, d.y, 0.0).length().clamp(NEAREST, FARTHEST);
        Pose { at, angle: heading_of(d), height: d.z - ABOVE * distance, distance, room: distance }
    }

    /// The same with its angle within half a turn of `angle`: it goes there the short way.
    pub fn around(self, angle: f32) -> Pose {
        Pose { angle: angle + wrap_angle(self.angle - angle), ..self }
    }

    /// Whether the walls around it are the same as around `o`.
    fn is_near(self, o: Pose) -> bool {
        let near = |a: f32, b: f32| (a - b).abs() < 0.03;
        self.at.distance(o.at) < 0.05 && near(self.angle, o.angle) && near(self.height, o.height) && near(self.distance, o.distance)
    }

    /// After `dt` seconds of steering.
    pub fn steered(self, s: Steer, dt: f32) -> Pose {
        if s == Steer::NONE {
            return self;
        }
        // Two short steps are the same as a long one.
        let part = 1.0 - eased((s.zoom * dt).abs());
        let distance = if s.zoom < 0.0 { self.distance / part } else { self.distance * part };
        Pose {
            angle: self.angle + s.turn * dt,
            height: (self.height + s.up * dt).clamp(LOWEST, HIGHEST),
            distance: distance.clamp(NEAREST, FARTHEST),
            ..self
        }
    }

    /// Part of the way to `to`.
    pub fn mixed(self, to: Pose, part: f32) -> Pose {
        Pose::each([self, to], |[a, b]| a + (b - a) * part)
    }

    /// One pose made of several, number by number.
    fn each<const N: usize>(poses: [Pose; N], f: impl Fn([f32; N]) -> f32) -> Pose {
        let of = |number: fn(&Pose) -> f32| f(poses.each_ref().map(number));
        Pose {
            at: Vec3::new(of(|p| p.at.x), of(|p| p.at.y), of(|p| p.at.z)),
            angle: of(|p| p.angle),
            height: of(|p| p.height),
            distance: of(|p| p.distance),
            room: of(|p| p.room),
        }
    }

    /// The camera and the point it looks at, if there were no walls.
    fn line(self, distance: f32) -> (Vec3, Vec3) {
        let ahead = forward(self.angle);
        let aside = Vec3::new(ahead.y, -ahead.x, 0.0) * (ASIDE * distance);
        let target = self.at + Vec3::UP * self.height + aside;
        (target + ahead * distance + Vec3::UP * (ABOVE * distance), target)
    }

    /// The camera, the point it looks at and the angle of the picture. Close to a wall the angle
    /// grows, so that as much of the character stays in the picture.
    pub fn shot(self) -> (Vec3, Vec3, f32) {
        let distance = self.distance.min(self.room);
        let (from, target) = self.line(distance);
        (from, target, (FOV * self.distance / distance).clamp(FOV, WIDE_FOV))
    }
}

/// A camera on its way. It starts as gently as it arrives, like something on a spring that is damped
/// just enough not to swing past.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glide {
    pub now: Pose,
    /// What each number of `now` changes by in a second.
    speed: Pose,
}

impl Default for Glide {
    fn default() -> Glide {
        Glide::at(Pose::NONE)
    }
}

impl Glide {
    /// Standing still.
    pub const fn at(now: Pose) -> Glide {
        Glide { now, speed: Pose { at: Vec3::ZERO, angle: 0.0, height: 0.0, distance: 0.0, room: 0.0 } }
    }

    /// Goes on for `dt` seconds.
    pub fn go(&mut self, mut to: Pose, k: f32, dt: f32) {
        // Farther than anyone walks in a moment: the game moved them.
        if self.now.at.distance(to.at) > 1.2 {
            (self.now.at, self.speed.at) = (to.at, Vec3::ZERO);
        }
        // What it follows is at most as far ahead as the highest speed keeps it.
        let ahead = 2.0 * SWING / k;
        to.angle = self.now.angle + (to.angle - self.now.angle).clamp(-ahead, ahead);
        // The spring's own formula, so one long step ends where many short ones do.
        let (left, old) = (1.0 - eased(k * dt), [self.now, self.speed, to]);
        self.now = Pose::each(old, |[now, speed, to]| to + (now - to + (speed + k * (now - to)) * dt) * left);
        self.speed = Pose::each(old, |[now, speed, to]| (speed - (speed + k * (now - to)) * k * dt) * left);
    }
}

/// The camera of the open menu.
#[derive(Default)]
pub struct Studio {
    /// The angle from the character's front, how much more it is because of a wall, and the front itself.
    turn: f32,
    detour: f32,
    front: f32,
    want: Pose,
    /// Where it was to be when the walls were looked at last, when that was, and how long to wait
    /// after it, both in microseconds.
    seen: Pose,
    seen_at: u64,
    wait: u64,
    /// What the player does with it, and whether they have since the last view.
    steer: Steer,
    steering: bool,
    /// They look at the other side.
    flipped: bool,
    /// When it was moved last, in microseconds. 0: it is off.
    moved: u64,
    /// The picture comes from [`smooth`].
    drawn: bool,
    /// How many pictures that had by the last tick, and the ticks without a new one.
    pictures: u32,
    missed: u32,
    /// The script camera and where it is, if there is one.
    cam: Option<Camera>,
    way: Glide,
    since: u64,
    /// The script cameras the picture is still on its way back from.
    leaving: Rc<RefCell<Vec<Camera>>>,
}

/// What a line from the character to the camera meets: how far away it is, and whether it is a loose thing.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Met {
    far: f32,
    thing: bool,
}

/// The room on the way to the camera. `line` looks along it, that far aside and up, with loose things
/// or without. `None` if it can't be told.
fn room(line: impl Fn(f32, f32, bool) -> Option<Option<Met>>) -> Option<f32> {
    let far = |met: Option<Met>| met.map_or(FARTHEST, |m| m.far - WALL_GAP);
    let first = line(0.0, 0.0, true)?;
    let Some(Met { far: near, thing: true }) = first else {
        return Some(far(first));
    };
    let walls = far(line(0.0, 0.0, false)?);
    let there = |aside, up| Some(line(aside, up, true)?.is_some_and(|m| m.far > CARRIED && (m.far - near).abs() < TALL));
    if near > CARRIED && there(0.0, TALL)? && (there(WIDE, 0.0)? || there(-WIDE, 0.0)?) {
        return Some(walls.min(near - WALL_GAP));
    }
    Some(walls)
}

/// Whether the menu's camera waits while the game shows another script camera. The game has one for
/// whatever the character does by themselves, like leaning on a railing after the story has loaded,
/// and that lasts until they are moved. Drawing over it does no harm, and it is back when the menu
/// closes. A script camera of our own would end it, and one that is on its way out has to be gone
/// first.
fn has_to_wait(called: bool, leaving: bool) -> bool {
    !called || leaving
}

/// How far to turn from where a view has the camera, and the room there: not at all if there is `enough`,
/// else to a side. `now` is how far it is turned already. `None` if the walls can't be told.
fn way_around(now: f32, enough: f32, room: impl Fn(f32) -> Option<f32>) -> Option<(f32, f32)> {
    let mut best = (0.0, room(0.0)?);
    // A breath of the character must not make it go back and forth.
    if best.1 >= enough * if now == 0.0 { 1.0 } else { WORTH } {
        return Some(best);
    }
    if now != 0.0 {
        best = (now, room(now)?);
        if best.1 >= enough {
            return Some(best);
        }
    }
    for side in SIDES {
        let (left, right) = (room(side)?, room(-side)?);
        let it = if right > left { (-side, right) } else { (side, left) };
        if it.1 >= enough {
            return Some(it);
        }
        if it.1 > best.1 * WORTH {
            best = it;
        }
    }
    Some(best)
}

impl Studio {
    /// Goes to a view, the short way around.
    pub fn look(&mut self, v: View) {
        self.turn += wrap_angle(v.turn - self.turn);
        self.want.height = v.height;
        self.want.distance = v.distance;
        self.flipped = false;
        self.let_go();
    }

    /// To the other side of the character.
    pub fn flip(&mut self) {
        self.turn += PI;
        self.flipped = !self.flipped;
        self.let_go();
    }

    fn let_go(&mut self) {
        self.steer = Steer::NONE;
        self.steering = false;
        self.seen_at = 0;
    }

    /// Goes on with what the player did until now, and takes what they do from now on.
    fn steer(&mut self, m: Moves, dt: f32) {
        let to = self.want.steered(self.steer, dt);
        self.turn += self.steer.turn * dt;
        (self.want.height, self.want.distance) = (to.height, to.distance);
        self.steer = Steer::of(m);
        if self.steer != Steer::NONE && !self.steering {
            // From here on the player says where it goes.
            self.steering = true;
            self.turn += core::mem::take(&mut self.detour);
        }
    }

    /// How far it is turned because of a wall, and the room it has.
    #[cfg(feature = "watch")]
    pub fn walls(&self) -> (f32, f32) {
        (self.detour, self.want.room)
    }

    pub fn is_on(&self) -> bool {
        self.drawn || self.cam.is_some()
    }

    /// Whether the picture has arrived where the view wants it, so that every photo of a kind looks alike:
    /// the player didn't move it, and no wall keeps it away.
    pub fn is_still(&self) -> bool {
        let now = if self.drawn { smooth::now() } else { self.cam.map(|_| self.way.now) };
        !self.steering
            && !self.flipped
            && self.detour.abs() <= ASKEW
            && self.want.room >= ROOMY * self.want.distance
            && now.is_some_and(|n| n.is_near(self.want))
    }

    /// Moves the camera, and switches it on first if it is off. An error means that the camera is
    /// off now.
    pub fn tick(&mut self, g: &Game<'_>, m: Moves) -> viper::Result<()> {
        let done = self.follow(g, m);
        if done.is_err() {
            self.stop(g);
        }
        done
    }

    fn follow(&mut self, g: &Game<'_>, m: Moves) -> viper::Result<()> {
        let me = g.player()?;
        let (at, heading, us) = (me.position()?, me.heading()?, sys::now_us());
        let dt = if self.moved == 0 { 0.0 } else { seconds(self.moved, us) };
        self.moved = us;
        self.steer(m, dt);
        self.want.at = at;
        self.front += wrap_angle(heading - self.front);
        let straight = self.front + self.turn;
        self.want.angle = straight + self.detour;
        if self.has_to_look(us) {
            // Not a free line of sight: as near as the first thing in the way. No answer: no change.
            let (want, body) = (self.want, me.entity());
            let room = |turn: f32| {
                let (from, target) = Pose { angle: straight + turn, ..want }.line(want.distance);
                let ahead = forward(straight + turn);
                room(|aside, up, things| {
                    let by = Vec3::new(ahead.y, -ahead.x, 0.0) * aside + Vec3::UP * up;
                    let hits = if things { WALLS | Hits::OBJECTS } else { WALLS };
                    let hit = g.time("walls", || g.raycast(target + by, from + by, hits, Some(&body))).ok()?;
                    Some(hit.map(|h| Met {
                        far: h.position.distance(target + by),
                        thing: h.entity.is_some_and(|e| e.kind() == EntityKind::Object),
                    }))
                })
            };
            let way = if self.steering { room(0.0).map(|r| (0.0, r)) } else { way_around(self.detour, CRAMPED * want.distance, room) };
            if let Some((detour, room)) = way {
                self.detour = detour;
                self.want.angle = straight + detour;
                self.want.room = room.max(WALL_NEAREST);
            }
            let now = sys::now_us();
            (self.seen, self.seen_at) = (self.want, now);
            self.wait = (now.saturating_sub(us) * PATIENCE).clamp(SOONEST, LATEST);
        }
        self.cam = self.cam.filter(|c| c.exists());
        let called = self.is_called();
        let scene = self.cam.is_none() && g.cameras_rendering();
        if scene && has_to_wait(called, !self.leaving.borrow().is_empty()) {
            if core::mem::take(&mut self.drawn) {
                smooth::leave();
            }
            return Ok(());
        }
        let k = if self.steering { QUICK } else { EASY };
        if called {
            self.draw(g, k, us, scene)?;
        } else {
            self.step(g, k, dt)?;
        }
        let now = sys::now_ms();
        if let Some(cam) = self.cam.filter(|_| now > self.since + SHOWN_MS && !g.cameras_rendering()) {
            viper::log!("camera: the game switched it off; on again");
            self.since = now;
            g.render_cameras(&cam, 0)?;
        }
        Ok(())
    }

    /// Whether it is time to look for walls again.
    fn has_to_look(&self, us: u64) -> bool {
        let wait = if self.want.is_near(self.seen) { self.wait * STILL } else { self.wait };
        self.seen_at == 0 || us >= self.seen_at + wait
    }

    /// Whether the game draws through [`smooth`]. Right after that went in it may not have had the
    /// time yet.
    fn is_called(&mut self) -> bool {
        if !smooth::is_installed() {
            return false;
        }
        let pictures = smooth::pictures();
        self.missed = if pictures == self.pictures { self.missed + 1 } else { 0 };
        self.pictures = pictures;
        if self.missed == MISSES {
            viper::log!("camera: the game draws in another way (after {pictures} pictures); a script camera does it");
        }
        self.missed < MISSES
    }

    /// Lets [`smooth`] move the picture.
    fn draw(&mut self, g: &Game<'_>, k: f32, us: u64, scene: bool) -> viper::Result<()> {
        let Some(game) = smooth::game_camera() else {
            // The first picture is still to come, or the game has none to start from just now.
            self.drawn = false;
            return Ok(());
        };
        let mut from = None;
        if !core::mem::replace(&mut self.drawn, true) {
            let d = game - self.want.at;
            if self.cam.is_none() && !scene && Vec3::new(d.x, d.y, 0.0).length() < EYES {
                // The game leaves the head out for its own camera only. This one stays where it is.
                self.way = Glide::at(self.want);
                self.start(g, 0)?;
            }
            from = self.cam.map(|_| self.way.now);
        }
        smooth::show(Aim { want: self.want, steer: self.steer, k, us }, from);
        Ok(())
    }

    /// Moves the picture with a script camera.
    fn step(&mut self, g: &Game<'_>, k: f32, dt: f32) -> viper::Result<()> {
        let was_drawn = core::mem::take(&mut self.drawn);
        if was_drawn || self.cam.is_none() {
            self.way = Glide::at(smooth::now().filter(|_| was_drawn).unwrap_or(self.want));
            smooth::end();
        }
        self.way.go(self.want, k, dt);
        match self.cam {
            Some(cam) => self.set(cam),
            None => self.start(g, if was_drawn { 0 } else { BLEND_MS }),
        }
    }

    /// Switches a script camera on.
    fn start(&mut self, g: &Game<'_>, blend_ms: u32) -> viper::Result<()> {
        let (from, target, fov) = self.way.now.shot();
        let cam = g.create_camera(from, look_rotation(from, target), fov)?;
        if let Err(e) = g.render_cameras(&cam, blend_ms) {
            cam.destroy();
            return Err(e);
        }
        (self.cam, self.since) = (Some(cam), sys::now_ms());
        Ok(())
    }

    fn set(&self, cam: Camera) -> viper::Result<()> {
        let (position, target, fov) = self.way.now.shot();
        cam.set_view(CameraView { position, rotation: look_rotation(position, target), fov })
    }

    /// Gives the picture back to the game.
    pub fn stop(&mut self, g: &Game<'_>) {
        (self.moved, self.detour) = (0, 0.0);
        self.let_go();
        let was_drawn = core::mem::take(&mut self.drawn);
        let Some(cam) = self.cam.take() else {
            if was_drawn {
                smooth::leave();
            }
            return;
        };
        if was_drawn {
            // Exactly where the picture is, or it would jump before it goes back.
            self.way = Glide::at(smooth::now().unwrap_or(self.way.now));
            let _ = self.set(cam);
        }
        smooth::end();
        let blend_ms = if was_drawn { 0 } else { BLEND_MS };
        let stopped = g.stop_rendering_cameras(blend_ms);
        let leaving = self.leaving.clone();
        leaving.borrow_mut().push(cam);
        g.after(u64::from(blend_ms) + 150, move |_| {
            leaving.borrow_mut().retain(|c| *c != cam);
            cam.destroy();
            Ok(())
        });
        if let Err(e) = stopped {
            viper::log!("camera: can't give the picture back: {e}");
        }
    }

    /// The same, at once: the mod is going away and has no later.
    pub fn stop_now(&mut self, g: &Game<'_>) {
        smooth::end();
        (self.moved, self.drawn) = (0, false);
        let mut cams = core::mem::take(&mut *self.leaving.borrow_mut());
        cams.extend(self.cam.take());
        if !cams.is_empty() {
            let _ = g.stop_rendering_cameras(0);
            cams.into_iter().for_each(Camera::destroy);
        }
    }
}

/// How far a photo may be from the side, and the least part of the way to the camera that must be free.
const ASKEW: f32 = 0.65;
const ROOMY: f32 = 0.85;

#[cfg(test)]
mod tests {
    use alloc::vec::Vec;

    use super::*;
    use crate::views::{FACE, UPPER};

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    #[test]
    fn easing_is_the_real_thing() {
        for x in [0.0f32, 0.01, 0.3, 1.0, 3.0] {
            assert!(near(eased(x), 1.0 - (-x).exp()), "{x}");
        }
        assert!(eased(1e9) <= 1.0 && eased(f32::NAN).is_nan());
    }

    #[test]
    fn it_stands_in_front_and_looks_back() {
        // Facing north, so the camera is north of them and looks south.
        let p = Pose { at: Vec3::new(10.0, 20.0, 5.0), ..Pose::default() };
        let (from, target, fov) = p.shot();
        assert!(from.y > 22.0 && near(target.y, 20.0) && fov == FOV);
        // The character is right of the middle: the camera looks at a point to their left on the
        // picture, which is east of them.
        assert!(target.x > p.at.x);
        // A quarter turn to their left: west of them.
        let side = Pose { angle: PI / 2.0, ..p }.shot().0;
        assert!(side.x < 8.0);
    }

    #[test]
    fn a_wall_brings_it_closer_and_widens_the_picture() {
        let p = Pose { room: 1.9, ..Pose::default() };
        let (from, target, fov) = p.shot();
        assert!(from.distance(target) < 2.0);
        assert!(fov > FOV && fov <= WIDE_FOV);
        assert_eq!(Pose { room: 0.4, ..p }.shot().2, WIDE_FOV);
    }

    #[test]
    fn a_door_is_a_wall_and_a_chair_is_not() {
        let met = |far, thing| Some(Some(Met { far, thing }));
        // Nothing, a wall, and no answer.
        assert_eq!(room(|_, _, _| Some(None)), Some(FARTHEST));
        assert_eq!(room(|_, _, _| met(2.0, false)), Some(2.0 - WALL_GAP));
        assert_eq!(room(|_, _, _| None), None);
        // A door 1 m away, in front of a wall that is 3 m away. It ends 0.1 m left of the middle.
        let door = |aside: f32, _: f32, things: bool| if things && aside > -0.1 { met(1.0, true) } else { met(3.0, false) };
        assert_eq!(room(door), Some(1.0 - WALL_GAP));
        // The back of a chair, a lamp post, and what the character holds.
        let chair = |_: f32, up: f32, things: bool| if things && up < 0.2 { met(1.0, true) } else { met(3.0, false) };
        let post = |aside: f32, _: f32, things: bool| if things && aside.abs() < 0.1 { met(1.0, true) } else { met(3.0, false) };
        let held = |_: f32, _: f32, things: bool| if things { met(0.3, true) } else { Some(None) };
        assert_eq!((room(chair), room(post), room(held)), (Some(3.0 - WALL_GAP), Some(3.0 - WALL_GAP), Some(FARTHEST)));
    }

    #[test]
    fn a_wall_right_in_front_is_seen_from_the_side() {
        // A wall 0.6 m in front of the character, who has a lot of room behind them.
        let wall = |turn: f32| Some(if turn.cos() > 0.05 { (0.6 / turn.cos() - WALL_GAP).min(FARTHEST) } else { FARTHEST });
        let (turn, room) = way_around(0.0, 1.4, wall).unwrap();
        assert!(turn.abs() == 1.2 && room >= 1.4, "{turn} {room}");
        // It stays there until there is clearly enough room again.
        assert_eq!(way_around(turn, 1.5, |t| Some(if t == 0.0 { 1.6 } else { 3.0 })), Some((turn, 3.0)));
        assert_eq!(way_around(turn, 1.5, |_| Some(2.0)), Some((0.0, 2.0)));
        // Enough room: nothing changes. None anywhere: only for a side that is clearly better.
        assert_eq!(way_around(0.0, 1.5, |_| Some(1.5)), Some((0.0, 1.5)));
        assert_eq!(way_around(0.0, 1.5, |t| Some(if t == 0.0 { 1.0 } else { 1.1 })), Some((0.0, 1.0)));
        assert_eq!(way_around(0.0, 1.5, |t| Some(if t == -1.8 { 1.4 } else { 0.5 })), Some((-1.8, 1.4)));
        assert_eq!(way_around(0.6, 1.5, |_| None), None);
        // Whoever steers goes on from where the picture is, and isn't turned any more.
        let mut s = Studio { detour: 1.2, ..Studio::default() };
        s.steer(Moves { turn: 1.0, ..Moves::default() }, 0.05);
        assert!(s.steering && s.detour == 0.0 && near(s.turn, 1.2));
    }

    #[test]
    fn a_new_view_is_reached_the_short_way() {
        let mut s = Studio::default();
        s.look(View { turn: -3.0, ..UPPER });
        s.look(View { turn: 3.0, ..UPPER });
        assert!(near(s.turn, 3.0 - 2.0 * PI));
        s.flip();
        assert!(near(wrap_angle(s.turn), 3.0 - PI));
        s.look(FACE);
        assert!(near(wrap_angle(s.turn), 0.0));
        assert_eq!(s.want.distance, FACE.distance);
    }

    #[test]
    fn a_scene_of_the_game_is_drawn_over() {
        assert!(!has_to_wait(true, false), "the character leans on a railing");
        assert!(has_to_wait(false, false), "a script camera would end the scene");
        assert!(has_to_wait(true, true), "our own is on its way out");
    }

    #[test]
    fn walls_are_looked_at_when_something_changed() {
        let mut s = Studio { wait: SOONEST, ..Studio::default() };
        assert!(s.has_to_look(5), "never done yet");
        (s.seen, s.seen_at) = (s.want, 1_000);
        assert!(!s.has_to_look(1_000 + SOONEST) && s.has_to_look(1_000 + SOONEST * STILL));
        s.want.angle += 0.2;
        assert!(!s.has_to_look(999 + SOONEST) && s.has_to_look(1_000 + SOONEST));
        s.look(FACE);
        assert!(s.has_to_look(1_001), "a new view is somewhere else");
    }

    #[test]
    fn steering_stays_within_reach() {
        let mut s = Studio::default();
        for _ in 0..500 {
            s.steer(Moves { turn: 1.0, up: 1.0, zoom: 1.0, ..Moves::default() }, 0.033);
        }
        assert_eq!((s.want.height, s.want.distance), (HIGHEST, NEAREST));
        assert!(s.turn < -30.0 && s.steering);
        s.look(UPPER);
        assert!(!s.steering && s.steer == Steer::NONE);
        for _ in 0..500 {
            s.steer(Moves { up: -1.0, zoom: -1.0, ..Moves::default() }, 0.033);
        }
        assert_eq!((s.want.height, s.want.distance), (LOWEST, FARTHEST));
    }

    #[test]
    fn steering_is_the_same_in_short_and_long_steps() {
        let start = Pose { angle: 7.0, ..Pose::default() };
        for zoom in [ZOOM, -ZOOM] {
            let s = Steer { turn: TURN, up: -RISE, zoom };
            let long = start.steered(s, 0.09);
            let short = (0..9).fold(start, |p, _| p.steered(s, 0.01));
            assert!(near(long.angle, 7.0 + 0.09 * TURN) && near(long.angle, short.angle));
            assert!(near(long.height, short.height) && near(long.distance, short.distance));
            assert_eq!(long.distance < start.distance, zoom > 0.0);
        }
        // What the player does counts from the tick that sees it until the next one.
        let mut s = Studio::default();
        s.steer(Moves { turn: 1.0, ..Moves::default() }, 0.05);
        assert_eq!(s.turn, 0.0);
        s.steer(Moves::default(), 0.05);
        assert!(near(s.turn, -0.05 * TURN));
        s.steer(Moves::default(), 0.05);
        assert!(near(s.turn, -0.05 * TURN));
    }

    #[test]
    fn it_starts_where_the_games_camera_is() {
        let at = Vec3::new(-300.0, 80.0, 12.0);
        for camera in [at + Vec3::new(0.3, -3.4, 0.7), at + Vec3::new(2.0, 1.0, -0.4), at + Vec3::new(-1.0, 0.1, 0.0)] {
            let p = Pose::of_camera(camera, at);
            assert!(p.shot().0.distance(camera) < 0.25, "{camera:?}: {:?}", p.shot().0);
            assert_eq!(p.shot().2, FOV);
        }
        assert!(near(Pose { angle: 7.0, ..Pose::default() }.around(0.5).angle, 7.0 - 2.0 * PI));
    }

    #[test]
    fn a_long_wait_is_one_step() {
        assert_eq!((seconds(5, 5), seconds(9, 5), seconds(0, 50_000_000)), (0.0, 0.0, LONGEST_STEP));
        assert!(near(seconds(1_000_000, 1_016_667), 0.016_667));
    }

    #[test]
    fn a_jump_of_the_game_is_not_followed_slowly() {
        let start = Glide::at(Pose::default());
        let mut far = start;
        far.go(Pose { at: Vec3::new(50.0, 0.0, 0.0), ..start.now }, EASY, 0.03);
        assert_eq!((far.now.at.x, far.speed.at), (50.0, Vec3::ZERO));
        let mut near = start;
        near.go(Pose { at: Vec3::new(0.5, 0.0, 0.0), ..start.now }, EASY, 0.03);
        assert!(near.now.at.x > 0.0 && near.now.at.x < 0.1);
    }

    /// The angle after each of these pictures.
    fn turned(to: f32, k: f32, rate: u32, pictures: u32) -> Vec<f32> {
        let mut way = Glide::default();
        (0..pictures)
            .map(|_| {
                way.go(Pose { angle: to, ..Pose::default() }, k, 1.0 / rate as f32);
                way.now.angle
            })
            .collect()
    }

    #[test]
    fn it_starts_as_gently_as_it_arrives() {
        for (to, k) in [(0.5, EASY), (0.5, QUICK), (PI, EASY), (-PI, QUICK)] {
            let way = turned(to, k, 60, 90);
            let steps: Vec<f32> = [0.0].iter().chain(&way).zip(&way).map(|(a, b)| (b - a) * to.signum()).collect();
            let most = steps.iter().copied().fold(0.0, f32::max);
            assert!(steps[0] < 0.5 * most && steps[89] < 0.02 * most, "{to} {k}: {steps:?}");
            // Never past it and never back, and no faster than the eye can follow.
            assert!(steps.iter().all(|s| *s >= -1e-6) && most <= SWING / 60.0 + 1e-4, "{to} {k}: {most}");
            assert!(near(way[89], to));
        }
        // To the other side in less than a second, to the next part of the body in less than half.
        assert!(PI - turned(PI, EASY, 60, 54)[53] < 0.1);
        assert!(0.5 - turned(0.5, EASY, 60, 27)[26] < 0.01);
    }

    #[test]
    fn it_goes_the_same_way_at_every_frame_rate() {
        for (to, tolerance) in [(0.5, 1e-3), (PI, 0.2)] {
            let [slow, fast] = [30, 240].map(|rate| turned(to, EASY, rate, rate / 5)[rate as usize / 5 - 1]);
            assert!((slow - fast).abs() < tolerance, "{to}: {slow} {fast}");
        }
    }
}
