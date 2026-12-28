//! Who the story characters and celebrities are, so that what they wear can be found by their
//! name. The names are from Kerosene's ped list (MIT, <https://github.com/ACDevkit/Kerosene>).

const OWNERS: &[(u64, &str)] = &[
    (0x4B5B3483DC519808, "Kodak Black"),
    (0x4C705A0AB29A91FF, "Cameo (BU)"),
    (0x5780ABBEB2542BD8, "Cameo (DJ BD)"),
    (0x6C0884DAF00C83F0, "Cameo (DJ SJ)"),
    (0x6DE3FCE7BB060BFD, "Nick Dejunco"),
    (0xAC9C64FD18F2D324, "Mud Puke"),
    (0xB4F612524ED9E2FB, "Sexyy Red"),
    (0xB946CB1AE368E75F, "Cameo (SK)"),
];

/// The name of the model with this hash, if it is somebody in particular.
pub fn name(model: u64) -> Option<&'static str> {
    if let Ok(i) = OWNERS.binary_search_by_key(&model, |o| o.0) {
        return Some(OWNERS[i].1);
    }
    // The story's characters, by the names the character list has for them. One who is named
    // after a kind of clothing would turn up in every search for it.
    let story = |page: u8| matches!(crate::npcs::SECTIONS[usize::from(page)].0, "Story characters" | "More story women" | "More story men");
    let found = crate::npcs::NPCS.iter().find(|n| n.0 == model && story(n.2))?;
    Some(found.3).filter(|name| !name.starts_with("Watch"))
}
