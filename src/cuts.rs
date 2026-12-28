//! What the 3D model of a piece says about its cut: baggy jeans, a hood that is up, a nose ring, a
//! watch by Crowex. The game has no name for what only NPCs wear, and its own words say less.
//!
//! `cuts.txt` is written by `tools/make_cuts.py`; whose work is in it is said there.

use alloc::vec::Vec;

const TEXT: &str = include_str!("cuts.txt");
/// How many digits a model has in the file.
const DIGITS: usize = 16;

/// What starts with this is the whole name.
pub const WHOLE: char = '=';

/// Sorted by model.
#[derive(Default)]
pub struct Cuts(Vec<(u64, &'static str)>);

impl Cuts {
    pub fn read() -> Self {
        let lines = TEXT.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once('|'));
        let models = lines.flat_map(|(cut, all)| {
            all.as_bytes().chunks_exact(DIGITS).filter_map(move |d| Some((u64::from_str_radix(core::str::from_utf8(d).ok()?, 16).ok()?, cut)))
        });
        let mut out: Vec<_> = models.collect();
        out.sort_unstable();
        Cuts(out)
    }

    /// The words that come before the name of its kind, or the whole name after a [`WHOLE`]; empty if
    /// there is nothing to say.
    pub fn find(&self, model: u64) -> &'static str {
        self.0.binary_search_by_key(&model, |c| c.0).map_or("", |i| self.0[i].1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_read_as_a_whole() {
        let cuts = Cuts::read();
        let digits: usize = TEXT.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once('|')).map(|l| l.1.len()).sum();
        assert_eq!(cuts.0.len() * DIGITS, digits);
        assert!(cuts.0.len() > 1_000 && cuts.0.windows(2).all(|w| w[0].0 < w[1].0));
        for (model, cut) in &cuts.0 {
            let name = cut.trim_start_matches(WHOLE);
            assert_eq!(cuts.find(*model), *cut);
            assert!(!name.is_empty() && name.chars().count() < crate::names::MAX && name.is_ascii());
        }
        assert_eq!(cuts.find(1), "");
    }
}
