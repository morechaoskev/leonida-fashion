//! The hash files: one text file per category in the mod's `hashes` folder, for looking hashes up
//! outside the game or using them in another mod.

use alloc::format;
use alloc::string::{String, ToString};

use viper::appearance::Item;

use crate::brands::BRANDS;
use crate::designs::Tint;
use crate::names::count;
use crate::shelves::Shelf;
use crate::wardrobe::{Group, Outfit, Piece, Wardrobe};

/// The folder in the mod's own folder.
pub const FOLDER: &str = "hashes";

/// How many files there are: the categories, the outfits and the summary.
pub const FILES: usize = Shelf::ALL.len() + 2;
/// The last file, so it is there only once all others are.
pub const LAST: &str = "summary.txt";

/// A folder the way people look for it, which is from `AppData` on: with VIper the mod's files are in
/// VIper's folder, without it in one of its own.
pub fn from_app_data(folder: &str) -> &str {
    let folder = folder.trim_end_matches('\\');
    folder.find("\\AppData\\").map_or(folder, |i| &folder[i + 1..])
}

/// The name and text of file number `i`; from [`FILES`] on, the summary again.
pub fn file(w: &Wardrobe, i: usize) -> (String, String) {
    match i.checked_sub(Shelf::ALL.len()) {
        None => shelf(w, Shelf::ALL[i]),
        Some(0) => ("outfits.txt".to_string(), outfits(w)),
        Some(_) => (LAST.to_string(), summary(w)),
    }
}

/// Every piece of a category that the menu can show.
fn all_of(w: &Wardrobe, shelf: Shelf) -> impl Iterator<Item = &Piece> {
    w.pieces[..w.totals.listed].iter().filter(move |p| p.shelf() == Some(shelf))
}

fn shelf(w: &Wardrobe, shelf: Shelf) -> (String, String) {
    let of_shelf = || all_of(w, shelf);
    let mut out = format!("# {}: {} pieces\n", shelf.name(), count(of_shelf().count()));
    out += "# hash\tname\tbrand\tcolor\tplace\tworn by\tmade for\tstyles (the first is the default)\tgame name\tcomes with\n";
    for p in of_shelf() {
        line(&mut out, w, p);
    }
    (format!("{}.txt", shelf.file()), out)
}

fn line(out: &mut String, w: &Wardrobe, p: &Piece) {
    let place = p.path().replace('\u{203A}', "/");
    let color = if p.color.is_empty() { p.tint.map_or("", Tint::name) } else { &p.color };
    let brand = p.brand.map_or("", |b| BRANDS[usize::from(b)].0);
    *out += &format!("0x{:08X}\t{}\t{brand}\t{color}\t{place}\t{}\t{}\t", p.hash, p.label, p.worn_by(), p.who.text());
    for (i, v) in p.variants.iter().enumerate() {
        *out += &format!("{}0x{v:08X}", if i == 0 { "" } else { " " });
    }
    *out += &format!("\t{}\t", p.raw);
    match p.source.and_then(|s| w.sources.get(usize::from(s))) {
        Some(s) => *out += &format!("NPC model 0x{:016X} set 0x{:08X}\n", s.model.hash(), s.set),
        None => *out += "the game\n",
    }
}

fn outfits(w: &Wardrobe) -> String {
    let mut out = format!("# Complete outfits: {}\n", count(w.outfits.len()));
    out += "# hash\tname\tmade for\tpieces (hash:style)\tgame name\n";
    for Outfit { hash, label, raw, who, items, .. } in &w.outfits {
        out += &format!("0x{hash:08X}\t{label}\t{}\t", who.text());
        for (i, Item { hash, variant }) in items.iter().enumerate() {
            out += &format!("{}0x{hash:08X}:0x{variant:08X}", if i == 0 { "" } else { " " });
        }
        out += &format!("\t{raw}\n");
    }
    out
}

fn summary(w: &Wardrobe) -> String {
    let t = w.totals;
    let mut out = format!("Wardrobe Fashion {} by {}\n\n", env!("CARGO_PKG_VERSION"), env!("CARGO_PKG_AUTHORS"));
    out += &format!("{} pieces in the menu; {} of them are loaded in the game right now,\n", count(t.listed), count(t.live));
    out += "the others come with NPCs and are loaded when you put them on.\n";
    let groups = [
        (Group::Own, "for Jason & Lucia, with all tattoos, makeup and nails"),
        (Group::Npc, "from NPCs"),
        (Group::Big, "from NPCs, for big bodies"),
    ];
    for (group, text) in groups {
        out += &format!("{:>9} {text}\n", count(t.groups[group as usize]));
    }
    out += &format!("{} complete outfits.\n", count(t.outfits));
    out += &format!("{} pieces left out: heads, bodies, skin, wounds, dirt and children's clothes.\n\n", count(t.left_out));
    for s in Shelf::ALL {
        let n = all_of(w, s).count();
        out += &format!("{:<28}{:>7}  {}\n", format!("{}.txt", s.file()), count(n), s.name());
    }
    out += &format!("{:<28}{:>7}  Complete outfits\n", "outfits.txt", count(t.outfits));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wardrobe::tests::from_index;
    use std::collections::BTreeSet;

    #[test]
    fn the_message_says_where_the_files_are() {
        assert_eq!(from_app_data("C:\\Users\\player\\AppData\\Local\\WardrobeFashion\\"), "AppData\\Local\\WardrobeFashion");
        assert_eq!(from_app_data("D:\\VIper\\"), "D:\\VIper");
        assert_eq!(from_app_data(""), "");
    }

    #[test]
    fn every_piece_is_in_one_file() {
        let w = from_index();
        let files: Vec<(String, String)> = (0..FILES).map(|i| file(w, i)).collect();
        assert_eq!(files.iter().map(|f| &f.0).collect::<BTreeSet<_>>().len(), FILES);
        assert_eq!(files.last().unwrap().0, LAST);
        let mut hashes = BTreeSet::new();
        for (name, text) in &files[..Shelf::ALL.len()] {
            for l in text.lines().filter(|l| !l.starts_with('#')) {
                assert_eq!(l.split('\t').count(), 10, "{name}: {l}");
                assert!(hashes.insert(l.split('\t').next().unwrap().to_string()));
            }
        }
        assert_eq!(hashes.len(), w.totals.listed);
        assert!(files[..FILES - 1].iter().all(|f| files[FILES - 1].1.contains(&f.0)));
    }
}
