//! Whose tattoos are whose. The game only knows while it has somebody's clothes loaded, so this is from a
//! survey of everybody; `tools/make_tattoos.py` writes the list.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use crate::npcs::NPCS;

/// Somebody with tattoos.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Inked {
    /// Who it is, as a place in [`NPCS`].
    pub who: u16,
    /// What they have on the skin at once, a different one with some of their outfits. The most comes first.
    pub looks: Vec<Vec<u32>>,
    /// Every tattoo of theirs.
    pub all: Vec<u32>,
}

/// Reads the list, in the order of [`NPCS`], with only the tattoos there are.
pub fn read(is_there: impl Fn(u32) -> bool) -> Vec<Inked> {
    parse(include_bytes!("tattoos.bin"), is_there).unwrap_or_default()
}

/// Reads numbers, the lowest byte first.
struct Numbers<'a>(&'a [u8]);

impl Numbers<'_> {
    fn next(&mut self, bytes: usize) -> Option<u64> {
        let (number, rest) = self.0.split_at_checked(bytes)?;
        self.0 = rest;
        Some(number.iter().rev().fold(0, |all, b| all << 8 | u64::from(*b)))
    }

    /// So many of `hashes`.
    fn some(&mut self, n: u64, hashes: &[u32]) -> Option<Vec<u32>> {
        (0..n).map(|_| hashes.get(self.next(2)? as usize).copied()).collect()
    }
}

fn parse(data: &[u8], is_there: impl Fn(u32) -> bool) -> Option<Vec<Inked>> {
    let mut data = Numbers(data.strip_prefix(b"TAT1")?);
    let (tattoos, people) = (data.next(4)?, data.next(4)?);
    let hashes = (0..tattoos).map(|_| Some(data.next(4)? as u32)).collect::<Option<Vec<u32>>>()?;
    let places: BTreeMap<u64, u16> = NPCS.iter().enumerate().map(|(i, n)| (n.0, i as u16)).collect();
    let mut out = Vec::new();
    for _ in 0..people {
        let (model, looks, others) = (data.next(8)?, data.next(1)?, data.next(1)?);
        let mut found = Vec::new();
        for _ in 0..looks {
            let n = data.next(1)?;
            found.push(data.some(n, &hashes)?);
        }
        let mut all = data.some(others, &hashes)?;
        // The ones they have on come first.
        all.splice(0..0, found.iter().flatten().copied());
        let mut seen = BTreeSet::new();
        all.retain(|h| is_there(*h) && seen.insert(*h));
        // Half of a look would not be theirs.
        found.retain(|l: &Vec<u32>| l.iter().all(|h| is_there(*h)));
        if let Some(who) = places.get(&model).copied().filter(|_| !all.is_empty()) {
            out.push(Inked { who, looks: found, all });
        }
    }
    out.sort_by_key(|p| p.who);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_has_their_own() {
        let all = read(|_| true);
        assert!(all.len() > 1_000 && all.windows(2).all(|p| p[0].who < p[1].who));
        assert!(all.iter().all(|p| !p.all.is_empty() && p.looks.iter().flatten().all(|h| p.all.contains(h))));
        let of = |name: &str| all.iter().find(|p| NPCS[usize::from(p.who)].1 == name).unwrap();
        assert_eq!((&of("cs_dwnply").looks[..], &of("cs_dwnply").all[..]), (&[Vec::from([0x0712_2BEC])][..], &[0x0712_2BEC][..]));
        // Without one of the tattoos there is no such look any more.
        let some = read(|h| h != 0x0712_2BEC);
        assert!(!some.iter().any(|p| p.all.contains(&0x0712_2BEC)) && some.len() < all.len());
        assert!(parse(b"TAT1", |_| true).is_none() && parse(b"", |_| true).is_none());
    }
}
