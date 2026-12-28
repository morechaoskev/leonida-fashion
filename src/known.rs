//! What the game says about the pieces of NPCs while their clothing set is loaded, and VIper's list
//! doesn't: the 3D model, the name, and the styles and words where that list is wrong. Taken once
//! with the sets loaded and written down, so that the menu has a piece in the same place in every
//! session, and still has it there once it was put on. The same goes for what the menu leaves out: the
//! pieces that others are made from. Nobody in the game wears those, and many are all black.
//!
//! `known.bin` is written by `tools/make_known.py`, which says how it is laid out.

use alloc::vec::Vec;
use core::cmp::Ordering;

use crate::catalog::Raw;

const DATA: &[u8] = include_bytes!("known.bin");
const PIECE: usize = 12;
const HASH: usize = 4;

/// The tables of the file.
#[derive(Default)]
pub struct Known {
    models: Vec<u64>,
    names: Vec<&'static str>,
    numbers: Vec<u32>,
    pieces: &'static [u8],
    left_out: &'static [u8],
}

fn number(bytes: &[u8]) -> u64 {
    bytes.iter().rev().fold(0, |n, b| n << 8 | u64::from(*b))
}

/// The record of a piece in a table of records of this size, which start with their hash and are
/// sorted by it.
fn find(table: &'static [u8], size: usize, piece: u32) -> Option<&'static [u8]> {
    let (mut from, mut to) = (0, table.len() / size);
    while from < to {
        let mid = from.midpoint(to);
        let at = &table[mid * size..][..size];
        match (number(&at[..HASH]) as u32).cmp(&piece) {
            Ordering::Less => from = mid + 1,
            Ordering::Greater => to = mid,
            Ordering::Equal => return Some(at),
        }
    }
    None
}

impl Known {
    pub fn read() -> Self {
        Self::parse(DATA).unwrap_or_default()
    }

    fn parse(data: &'static [u8]) -> Option<Self> {
        let (head, rest) = data.strip_prefix(b"KNW1")?.split_at_checked(20)?;
        let [models, text, numbers, pieces, left_out] = [0, 4, 8, 12, 16].map(|i| number(&head[i..i + 4]) as usize);
        let (models, rest) = rest.split_at_checked(models * 8)?;
        let (text, rest) = rest.split_at_checked(text)?;
        let (numbers, rest) = rest.split_at_checked(numbers * 4)?;
        let (pieces, rest) = rest.split_at_checked(pieces * PIECE)?;
        Some(Known {
            models: models.chunks_exact(8).map(number).collect(),
            names: core::str::from_utf8(text).ok()?.lines().collect(),
            numbers: numbers.chunks_exact(4).map(|n| number(n) as u32).collect(),
            pieces,
            left_out: Some(rest).filter(|r| r.len() == left_out * HASH)?,
        })
    }

    /// Whether others are made from it and nobody wears it.
    pub fn is_left_out(&self, piece: u32) -> bool {
        find(self.left_out, HASH, piece).is_some()
    }

    /// Adds what is known to a piece from VIper's list, and gives its name.
    pub fn complete(&self, raw: &mut Raw) -> Option<&'static str> {
        let at = find(self.pieces, PIECE, raw.hash)?;
        let [model, name, styles, words] = [4, 6, 8, 10].map(|i| (number(&at[i..i + 2]) as usize).checked_sub(1));
        let list = |at: Option<usize>| {
            let (n, rest) = self.numbers.get(at?..)?.split_first()?;
            rest.get(..*n as usize)
        };
        if let Some(model) = model.and_then(|i| self.models.get(i)) {
            raw.model = *model;
        }
        if let Some(styles) = list(styles) {
            raw.variants = styles.to_vec();
        }
        if let Some(words) = list(words) {
            raw.look = words.to_vec();
        }
        self.names.get(name?).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_is_read_as_a_whole() {
        let k = Known::read();
        assert!(k.models.len() > 2_000 && k.names.len() > 5_000 && k.pieces.len() / PIECE > 27_000);
        assert!(k.models.windows(2).all(|w| w[0] < w[1]) && k.names.iter().all(|n| !n.trim().is_empty()));
        for (table, size) in [(k.pieces, PIECE), (k.left_out, HASH)] {
            let hashes: Vec<u32> = table.chunks_exact(size).map(|p| number(&p[..HASH]) as u32).collect();
            assert!(hashes.len() > 2_000 && hashes.windows(2).all(|w| w[0] < w[1]));
            assert!(hashes.iter().all(|h| find(table, size, *h).is_some()) && find(table, size, hashes[0] - 1).is_none());
        }
        assert!(Known::parse(&DATA[..DATA.len() - 1]).is_none() && Known::parse(&DATA[..9]).is_none());
    }

    #[test]
    fn it_completes_what_the_list_has() {
        let (k, index) = (Known::read(), crate::sets::index().unwrap());
        let (mut models, mut names, mut styles, mut words) = (0, 0, 0, 0);
        for (_, raw) in &index.pieces {
            let mut new = raw.clone();
            names += usize::from(k.complete(&mut new).is_some());
            models += usize::from(new.model != 0);
            styles += usize::from(new.variants != raw.variants);
            words += usize::from(new.look != raw.look);
            assert!(!new.variants.is_empty() && new.hash == raw.hash && new.kind == raw.kind);
        }
        assert!(models > 25_000 && names > 23_000 && styles > 7_000 && words > 2_000, "{models} {names} {styles} {words}");
        // A chain, and the black one it is made from.
        let of = |hash| {
            let mut raw = index.pieces.iter().find(|p| p.1.hash == hash).unwrap().1.clone();
            (k.complete(&mut raw), raw.model, k.is_left_out(hash))
        };
        let ((name, shape, is_out), base) = (of(0x9586_12AE), of(0x1281_9D1F));
        assert_eq!((name, is_out, base), (Some("Gold & White Stones"), false, (None, shape, true)));
    }
}
