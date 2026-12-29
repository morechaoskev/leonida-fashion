//! Another key for the menu, chosen on the settings page.
//!
//! With VIper its launcher gives the menu its key, on the Key Bindings tab. The file that runs
//! without VIper has no launcher: it writes the key into the mod's own settings, which the framework
//! reads on top of the others, and has the framework read them again.

use alloc::string::String;

use viper_rt::config::Config;

/// Whether the key is chosen here.
pub const IS_OURS: bool = cfg!(feature = "asi");

/// What can open the menu. Letters and digits are for searching in it, and the other keys move
/// around in it.
pub const KEYS: [&str; 12] = ["F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12"];

/// Where the framework has it, in every file of settings.
#[cfg_attr(not(feature = "asi"), allow(dead_code))]
pub const SETTING: &str = "keys.menu";

#[cfg_attr(not(feature = "asi"), allow(dead_code))]
const HEADER: &str = "# Saved by the mod; read on the next start on top of the other settings. Edit freely.\n";

/// The settings file with this key for the menu, and all else as it was.
#[cfg_attr(not(feature = "asi"), allow(dead_code))]
pub fn with_key(file: &str, key: &str) -> String {
    let (mut all, _) = Config::parse(file);
    all.remove(SETTING);
    all.set(SETTING, key);
    String::from(HEADER) + &all.to_toml()
}

/// Opens the menu with this key from now on.
#[cfg(all(feature = "asi", not(test)))]
pub fn choose(g: &viper::Game<'_>, key: &str) -> crate::dress::Answer {
    use crate::dress::reason;

    const FILE: &str = "settings.toml";
    let old = g.read_mod_text(FILE).unwrap_or_default();
    g.write_mod_file(FILE, with_key(&old, key).as_bytes()).map_err(reason)?;
    // Reading the settings again also reads the store again, and what isn't in its file yet is gone.
    g.store().save().map_err(reason)?;
    // SAFETY: `read_again` takes nothing, and only calls the framework.
    if unsafe { viper_rt::sys::spawn_thread(read_again, core::ptr::null_mut()) } {
        Ok(())
    } else {
        Err("the new key works after you start the game again".into())
    }
}

#[cfg(not(all(feature = "asi", not(test))))]
pub fn choose(_: &viper::Game<'_>, _: &str) -> crate::dress::Answer {
    Err("VIper gives this menu its key".into())
}

/// The framework reads the settings again as soon as no thread of the game is in the mod, so the mod
/// can't wait for it itself.
#[cfg(all(feature = "asi", not(test)))]
unsafe extern "system" fn read_again(_: *mut core::ffi::c_void) -> u32 {
    const BUSY: i32 = -1;
    let mut tries = 0;
    while viper::__private::reload_config() == BUSY && tries < 8 {
        tries += 1;
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_key_goes_into_the_file_and_the_rest_stays() {
        let old = "# a note\n[mod]\ncamera = false\nlayering = smart\n\n[keys]\nmenu = F3\nother = F4\n";
        let new = with_key(old, "F7");
        let (c, bad) = Config::parse(&new);
        assert!(bad.is_empty(), "{bad:?}");
        assert_eq!((c.get(SETTING), c.get("keys.other")), (Some("F7"), Some("F4")));
        assert_eq!((c.get("mod.camera"), c.get("mod.layering")), (Some("false"), Some("smart")));
        assert_eq!(new.matches("menu").count(), 1);
        assert_eq!(with_key(&new, "F7"), new);
    }

    #[test]
    fn it_works_without_a_file() {
        let (c, bad) = Config::parse(&with_key("", "F10"));
        assert!(bad.is_empty(), "{bad:?}");
        assert_eq!(c.get(SETTING), Some("F10"));
    }

    #[test]
    fn the_framework_knows_all_of_them() {
        assert!(KEYS.iter().all(|k| viper::Key::from_name(k).is_some_and(|key| key.name() == *k)));
        assert!(KEYS.contains(&crate::MENU_KEY));
    }
}
