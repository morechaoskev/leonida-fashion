//! What the 3D model of a piece says about it: the body it is made for, and its shape (a high top, a
//! polo shirt). The game itself says less, and nothing about the body: clothes for very heavy people
//! are in its list like all others, and don't fit the main characters.
//!
//! `models.txt` has the models by hash and, for pieces that are not loaded, the pieces. It is written
//! by `tools/make_models.py`; whose work is in it is said there.

use alloc::vec::Vec;

use crate::wardrobe::Who;

const TEXT: &str = include_str!("models.txt");

/// The body something is made for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Build {
    Usual,
    Heavy,
    Child,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape {
    pub who: Who,
    pub build: Build,
    /// Its page in the menu, empty if the shape doesn't say.
    pub page: &'static str,
}

/// Sorted by hash.
#[derive(Default)]
pub struct Models {
    models: Vec<(u64, Shape)>,
    pieces: Vec<(u32, Shape)>,
}

fn found<K: Ord + Copy>(all: &[(K, Shape)], hash: K) -> Option<Shape> {
    all.binary_search_by_key(&hash, |x| x.0).ok().map(|i| all[i].1)
}

impl Models {
    pub fn read() -> Self {
        let mut out = Models::default();
        let mut page = "";
        for line in TEXT.lines() {
            if let Some(name) = line.strip_prefix('@') {
                page = name;
                continue;
            }
            let (Some(letter), Some(hashes)) = (line.get(..1), line.get(2..)) else { continue };
            let (who, build) = match letter {
                "m" => (Who::Man, Build::Usual),
                "w" => (Who::Woman, Build::Usual),
                "M" => (Who::Man, Build::Heavy),
                "W" => (Who::Woman, Build::Heavy),
                "k" => (Who::Anyone, Build::Child),
                _ => continue,
            };
            let shape = Shape { who, build, page };
            let is_model = line.as_bytes()[1] == b'|';
            let digits = if is_model { 16 } else { 8 };
            for hash in (0..hashes.len() / digits).filter_map(|i| u64::from_str_radix(&hashes[i * digits..][..digits], 16).ok()) {
                if is_model {
                    out.models.push((hash, shape));
                } else {
                    out.pieces.push((hash as u32, shape));
                }
            }
        }
        out.models.sort_unstable_by_key(|m| m.0);
        out.pieces.sort_unstable_by_key(|p| p.0);
        out
    }

    /// What is known of a piece, best by the model it has in the game now (0 if that isn't known).
    pub fn find(&self, model: u64, piece: u32) -> Option<Shape> {
        found(&self.models, model).or_else(|| found(&self.pieces, piece))
    }

    #[cfg(test)]
    pub fn all(&self) -> impl Iterator<Item = (u64, Shape)> + '_ {
        self.models.iter().copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_read_as_a_whole() {
        let m = Models::read();
        let digits: usize = TEXT.lines().filter(|l| l.as_bytes().get(1) == Some(&b'|')).map(|l| l.len() - 2).sum();
        assert_eq!(m.models.len() * 16, digits);
        let digits: usize = TEXT.lines().filter(|l| l.as_bytes().get(1) == Some(&b':')).map(|l| l.len() - 2).sum();
        assert_eq!(m.pieces.len() * 8, digits);
        assert!(m.models.len() > 3_500 && m.pieces.len() > 4_500);
        assert!(m.models.windows(2).all(|w| w[0].0 < w[1].0) && m.pieces.windows(2).all(|w| w[0].0 < w[1].0));
        for build in [Build::Heavy, Build::Child] {
            assert!(m.models.iter().any(|x| x.1.build == build));
        }
    }

    #[test]
    fn a_model_says_more_than_the_list_of_pieces() {
        let m = Models::read();
        let (piece, by_piece) = m.pieces[0];
        let (model, by_model) = *m.models.iter().find(|x| x.1 != by_piece).unwrap();
        assert_eq!(m.find(0, piece), Some(by_piece));
        assert_eq!(m.find(model, piece), Some(by_model));
        assert_eq!(m.find(1, 1), None);
    }
}
