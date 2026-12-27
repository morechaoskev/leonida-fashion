//! For tests: saves what the game draws a character from, for looking at it outside the game.
//!
//! What comes out is `u64 address, u32 length, bytes` again and again, so that the pointers in it can
//! be followed as in the game. The first one is at 0 and has where to start.

use alloc::collections::BTreeSet;
use alloc::vec::Vec;

use viper::Ped;
use viper_rt::layout::game::{self as cmd, native_mesh as nm, ped_outfit as po, ENTITY_DRAWABLE};
use viper_rt::link::game_addr;

use crate::catalog::Mem;
use crate::fast;

/// The most bytes of one thing, and of all.
const MOST: usize = 4 << 20;
const MOST_IN_ALL: usize = 60 << 20;

#[derive(Default)]
struct Copy {
    m: Mem,
    out: Vec<u8>,
    seen: BTreeSet<usize>,
}

impl Copy {
    /// Saves `n` bytes, once.
    fn keep(&mut self, at: usize, n: usize) -> bool {
        if at == 0 || n == 0 || n > MOST || self.out.len() + n > MOST_IN_ALL {
            return false;
        }
        if !self.seen.insert(at) {
            return true;
        }
        let start = self.out.len();
        self.out.extend_from_slice(&(at as u64).to_le_bytes());
        self.out.extend_from_slice(&(n as u32).to_le_bytes());
        let mut done = 0;
        while done < n {
            let left = n - done;
            let is_read = if left >= 256 {
                self.m.get::<[u8; 256]>(at + done).map(|b| self.out.extend_from_slice(&b)).map(|()| 256)
            } else {
                self.m.get::<u8>(at + done).map(|b| self.out.push(b)).map(|()| 1)
            };
            let Some(k) = is_read else {
                self.out.truncate(start);
                return false;
            };
            done += k;
        }
        true
    }

    fn ptr(&mut self, at: usize) -> usize {
        self.m.get::<usize>(at).filter(|p| *p > 0x1_0000).unwrap_or(0)
    }

    fn u32(&mut self, at: usize) -> usize {
        self.m.get::<u32>(at).unwrap_or(0) as usize
    }

    fn u16(&mut self, at: usize) -> usize {
        usize::from(self.m.get::<u16>(at).unwrap_or(0))
    }

    /// One of the game's buffers with what is in it.
    fn buffer(&mut self, at: usize) {
        if self.keep(at, 0x80) {
            let n = self.u32(at + nm::SGA_BUF_ELEM_COUNT) * (self.u16(at + nm::SGA_BUF_STRIDE) & 0xFFF);
            for data in [nm::SGA_BUF_CPU_PTR, nm::SGA_BUF_GPU_ADDR] {
                let data = self.ptr(at + data);
                self.keep(data, n);
            }
        }
    }

    fn drawable(&mut self, at: usize, whole: bool) {
        if !self.keep(at, 0x140) {
            return;
        }
        for lod in (0..4).map(|i| at + nm::DRAWABLE_LODS + 8 * i) {
            let lod = self.ptr(lod);
            if !self.keep(lod, 0x20) {
                continue;
            }
            let (models, n) = (self.ptr(lod + nm::LOD_MODELS), self.u16(lod + nm::LOD_COUNT).min(64));
            self.keep(models, 8 * n);
            for model in (0..n).map(|i| models + 8 * i) {
                let model = self.ptr(model);
                if !self.keep(model, 0x60) {
                    continue;
                }
                let (bones, n) = (self.ptr(model + 0x28), self.u16(model + nm::MODEL_MATRIX_COUNT));
                self.keep(bones, 4 * n);
                let (geoms, n) = (self.ptr(model + nm::MODEL_GEOMS), self.u16(model + nm::MODEL_GEOM_COUNT).min(64));
                self.keep(geoms, 8 * n);
                for geom in (0..n).map(|i| geoms + 8 * i) {
                    let geom = self.ptr(geom);
                    if !self.keep(geom, 0x80) || !whole {
                        continue;
                    }
                    let [vb, ib, decl, skin, meshlet] =
                        [nm::GEOM_VB, nm::GEOM_IB, nm::GEOM_VDECL, nm::GEOM_PRESKIN, nm::GEOM_MESHLET].map(|o| self.ptr(geom + o));
                    self.buffer(vb);
                    let channels = self.ptr(vb + nm::VB_CHANNEL_LAYOUT);
                    self.keep(channels, 0x140);
                    self.buffer(ib);
                    self.keep(decl, 0x200);
                    self.buffer(skin);
                    self.keep(meshlet, 0x40);
                    let buffer = self.ptr(meshlet + nm::MD_BUFFER);
                    self.buffer(buffer);
                }
            }
        }
    }

    fn skeleton(&mut self, at: usize) {
        self.keep(at, 0x200);
        let (parts, n) = (at + nm::SKEL_DATA_ARRAY, self.u32(at + nm::SKEL_NUM_SUB_SKELS).min(16));
        for part in (0..n).map(|i| parts + 8 * i) {
            let part = self.ptr(part);
            if !self.keep(part, 0xA0) {
                continue;
            }
            let n = (self.u32(part + nm::SKEL_DATA_NUM_BONES) & 0xFFFF).min(2048);
            let [bones, joints, parents] =
                [nm::SKEL_DATA_BONES, nm::SKEL_DATA_INV_JOINTS, nm::SKEL_DATA_PARENTS].map(|o| self.ptr(part + o));
            self.keep(bones, nm::BONE_DATA_STRIDE * n);
            self.keep(joints, 0x40 * n);
            self.keep(parents, 2 * n);
        }
    }

    /// What is drawn; all of the pieces in `whole`.
    fn set(&mut self, at: usize, whole: &[u32]) {
        if !self.keep(at, 0x400) {
            return;
        }
        let n = self.u32(at + nm::RD_COMP_COUNT).min(64);
        let (records, entries, lists) = (self.ptr(at + nm::RD_COMP_RECORDS), self.ptr(at + nm::RD_COMP_ENTRIES), self.ptr(at + 0x90));
        let small = self.ptr(at + 0x10);
        self.keep(small, 16 * n);
        self.keep(records, po::RDREC_SIZE * n);
        self.keep(entries, nm::COMP_ENTRY_STRIDE * n);
        self.keep(lists, 64 * n);
        for i in 0..4 * n {
            let list = self.ptr(lists + 16 * i + 8);
            let bones = self.u16(list);
            self.keep(list, 2 + 2 * bones);
        }
        let (starts, bones, buffer) = (self.ptr(at + 0xA0), self.ptr(at + 0xB0), self.ptr(at + 0xA8));
        self.keep(starts, 8 * n);
        let many = self.u32(at + 0xB8).min(4096);
        self.keep(bones, 2 * many);
        self.buffer(buffer);
        for i in 0..n {
            let is_whole = whole.contains(&(self.u32(records + po::RDREC_SIZE * i + po::RDREC_ITEM_HASH) as u32));
            for o in [nm::COMP_DRW_LOW, nm::COMP_DRW_MID, nm::COMP_DRW_HD] {
                let drawable = self.ptr(entries + nm::COMP_ENTRY_STRIDE * i + o);
                self.drawable(drawable, is_whole);
            }
        }
    }
}

/// All that a ped is drawn from, with the vertices of the pieces in `whole`.
pub fn take(ped: &Ped<'_>, whole: &[u32]) -> Vec<u8> {
    let mut c = Copy::default();
    let at = ped.entity().address();
    let skeleton = fast::skeleton().unwrap_or(0);
    let start: [usize; 4] = [at, skeleton, game_addr(cmd::DWD_STORE), game_addr(0)];
    c.out.extend_from_slice(&0u64.to_le_bytes());
    c.out.extend_from_slice(&32u32.to_le_bytes());
    start.iter().for_each(|x| c.out.extend_from_slice(&(*x as u64).to_le_bytes()));
    c.keep(at, 0x200);
    let handler = c.ptr(at + ENTITY_DRAWABLE);
    c.keep(handler, 0x200);
    for set in [nm::DH_RENDER_DATA_RENDER, nm::DH_RENDER_DATA_MAIN] {
        let set = c.ptr(handler + set);
        c.set(set, whole);
    }
    c.skeleton(skeleton);
    c.out
}
