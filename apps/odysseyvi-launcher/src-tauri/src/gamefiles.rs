//! OdysseyVI 1.1.3B59: the game folder checked before playing: files still downloading (a torrent's
//! leftovers, such as `movies.rpf.!ut`), and, for the build OdysseyVI knows (1.0.2.1), every game file there
//! and the right size. A half-finished download otherwise starts and the game stops itself at once.

use std::path::Path;

/// The known build: its game_scarlett_master.exe's size.
const KNOWN_EXE: u64 = 120_181_760;

/// Every game file of build 1.0.2.1 and its size (from a complete copy).
const KNOWN: &[(&str, u64)] = &[
    ("amd_fidelityfx_loader_xbox.dll", 13312),
    ("amd_fidelityfx_upscaler_xbox.dll", 786432),
    ("anim.rpf", 4407626384),
    ("appdata0.rpf", 8880),
    ("appxmanifest.xml", 3394),
    ("audio.rpf", 28543454672),
    ("Bink2Scarlett.dll", 255488),
    ("Catalog000.bin", 815104),
    ("common.rpf", 6642192),
    ("concrt140.dll", 298992),
    ("data.rpf", 481544304),
    ("game_scarlett_master.exe", 120181760),
    ("gameos.xvd", 348069888),
    ("layout_3202719e-b4b4-421c-9f8f-70d1c4a7d60b_xs.xml", 13698),
    ("levels.rpf", 76155065056),
    ("libHttpClient.GDK.dll", 975856),
    ("microsoft_gameconfig.bin", 8192),
    ("MicrosoftGame.Config", 2542),
    ("movies.rpf", 8832481776),
    ("msvcp140_1.dll", 26104),
    ("msvcp140_2.dll", 187888),
    ("msvcp140_atomic_wait.dll", 57312),
    ("msvcp140_codecvt_ids.dll", 22008),
    ("msvcp140.dll", 565232),
    ("navmeshes.rpf", 6707512496),
    ("packs.rpf", 4798213264),
    ("resources.pri", 1152),
    ("script.rpf", 4358960),
    ("shaders.rpf", 411695600),
    ("textures.rpf", 192585024),
    ("Update.alignmentchunk", 1),
    ("vccorlib140.dll", 336888),
    ("vcomp140.dll", 72176),
    ("vcruntime140_1.dll", 37848),
    ("vcruntime140.dll", 97776),
    ("XboxBvhBuilder.dll", 884224),
    ("xbs_logo_150.png", 54536),
    ("xbs_logo_44.png", 7102),
    ("xbs_logo_480.png", 404663),
    ("xbs_logo_store.png", 29356),
    ("xbs_splash.png", 2507194),
    ("XCurl.dll", 199152),
    ("pack/core_bvh4/core_bvh4.rpf", 8297921520),
    ("pack/core_licenses/core_licenses_data.rpf", 13536),
    ("pack/core_restofworld/core_restofworld.rpf", 1295760752),
    ("pack/core_restofworld001/core_restofworld001.rpf", 791984),
    ("pack/shared_minigame000/shared_minigame000.rpf", 810581008),
    ("pack/shared_minigame000_bvh4/shared_minigame000_bvh4.rpf", 61987040),
    ("pack/story000/story000_script.rpf", 78023728),
    ("pack/story000/story000.rpf", 20022508672),
    ("pack/story000_bvh4/story000_bvh4.rpf", 5632),
    ("pack/story000_restofworld/story000_restofworld.rpf", 198354992),
    ("data/ttdb/graphics/ttdb_graphics.ttpf", 34411776),
    ("data/ttdb/interiors/ttdb_interiors_0_3.ttpf", 883202048),
    ("data/ttdb/interiors/ttdb_interiors_1_3.ttpf", 898113536),
    ("data/ttdb/interiors/ttdb_interiors_2_3.ttpf", 881431552),
    ("data/ttdb/interiors/ttdb_interiors_3_3.ttpf", 900875008),
    ("data/ttdb/lighting/lighting.ttpf", 151531776),
    ("data/ttdb/maps/ttdb_maps_0_7.ttpf", 1765679616),
    ("data/ttdb/maps/ttdb_maps_1_7.ttpf", 1746187776),
    ("data/ttdb/maps/ttdb_maps_2_7.ttpf", 1818806528),
    ("data/ttdb/maps/ttdb_maps_3_7.ttpf", 1787349760),
    ("data/ttdb/maps/ttdb_maps_4_7.ttpf", 1791670784),
    ("data/ttdb/maps/ttdb_maps_5_7.ttpf", 1840029440),
    ("data/ttdb/maps/ttdb_maps_6_7.ttpf", 1745923072),
    ("data/ttdb/maps/ttdb_maps_7_7.ttpf", 1755748608),
    ("data/ttdb/peds/decorations_0_3.ttpf", 494316032),
    ("data/ttdb/peds/decorations_1_3.ttpf", 510001152),
    ("data/ttdb/peds/decorations_2_3.ttpf", 491507456),
    ("data/ttdb/peds/decorations_3_3.ttpf", 497391360),
    ("data/ttdb/peds/peds_loose.ttpf", 135676160),
    ("data/ttdb/peds/ttdb_peds_0_3.ttpf", 953116416),
    ("data/ttdb/peds/ttdb_peds_1_3.ttpf", 965556736),
    ("data/ttdb/peds/ttdb_peds_2_3.ttpf", 937699072),
    ("data/ttdb/peds/ttdb_peds_3_3.ttpf", 957291520),
    ("data/ttdb/props/octa_imposters.ttpf", 983620352),
    ("data/ttdb/props/ttdb_props_0_3.ttpf", 1304458240),
    ("data/ttdb/props/ttdb_props_1_3.ttpf", 1256908800),
    ("data/ttdb/props/ttdb_props_2_3.ttpf", 1239990784),
    ("data/ttdb/props/ttdb_props_3_3.ttpf", 1328911616),
    ("data/ttdb/terrain/ttdb_terrain_0_7.ttpf", 2775084288),
    ("data/ttdb/terrain/ttdb_terrain_1_7.ttpf", 2739444480),
    ("data/ttdb/terrain/ttdb_terrain_2_7.ttpf", 2780145920),
    ("data/ttdb/terrain/ttdb_terrain_3_7.ttpf", 2718679808),
    ("data/ttdb/terrain/ttdb_terrain_4_7.ttpf", 2741339648),
    ("data/ttdb/terrain/ttdb_terrain_5_7.ttpf", 2674379008),
    ("data/ttdb/terrain/ttdb_terrain_6_7.ttpf", 2688808960),
    ("data/ttdb/terrain/ttdb_terrain_7_7.ttpf", 2828296704),
    ("data/ttdb/terrain/ttdb_terrain_image_based_0_1.ttpf", 1946070528),
    ("data/ttdb/terrain/ttdb_terrain_image_based_1_1.ttpf", 1890978048),
    ("data/ttdb/ui/platform.ttpf", 222976),
    ("data/ttdb/ui/ttdb_ui.ttpf", 845115648),
    ("data/ttdb/vehicles/ttdb_vehicles_loose_0_1.ttpf", 838474496),
    ("data/ttdb/vehicles/ttdb_vehicles_loose_1_1.ttpf", 890206208),
    ("data/ttdb/vehicles/ttdb_vehicles.ttpf", 195418624),
    ("data/ttdb/vfx/ttdb_vfx.ttpf", 238897664),
    ("data/ttdb/weapons/ttdb_weapons.ttpf", 1421518080),
    ("data/ttdb/weapons/weapon_liveries.ttpf", 739758848),
    ("pack/core_restofworld/data/ttdb/textures_loose.ttpf", 21081856),
    ("pack/core_restofworld/data/ttdb/peds/ttdb_peds.ttpf", 24529408),
    ("pack/core_restofworld/data/ttdb/props/ttdb_props.ttpf", 35286784),
    ("pack/core_restofworld/data/ttdb/ui/ttdb_ui.ttpf", 4729600),
    ("pack/core_restofworld/data/ttdb/vfx/ttdb_vfx.ttpf", 3129600),
    ("pack/core_restofworld001/data/ttdb/ui/ttdb_ui.ttpf", 38656),
    ("pack/shared_minigame000/data/ttdb/maps/ttdb_maps.ttpf", 193522176),
    ("pack/shared_minigame000/data/ttdb/terrain/ttdb_terrain_image_based.ttpf", 1427712),
    ("pack/story000/data/ttdb/maps/ttdb_maps.ttpf", 697378560),
    ("pack/story000/data/ttdb/terrain/ttdb_terrain_image_based.ttpf", 222333440),
    ("pack/story000/data/ttdb/vfx/ttdb_vfx.ttpf", 3357184),
];

/// The main archives every build has, checked when the build isn't the known one.
const MAIN: &[&str] = &["appdata0.rpf", "common.rpf", "anim.rpf", "audio.rpf", "data.rpf", "levels.rpf", "movies.rpf", "navmeshes.rpf", "packs.rpf", "script.rpf", "shaders.rpf", "textures.rpf"];

/// A download that isn't finished: uTorrent, qBittorrent, BitTorrent, browsers, aria2 and others.
pub fn unfinished(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    [".!ut", ".!qb", ".!bt", ".part", ".crdownload", ".aria2", ".downloading", ".partial", ".opdownload"].iter().any(|e| n.ends_with(e) || n.contains(&format!("{e}.")))
}

/// What's wrong with the game folder of `game_exe`, in plain words (nothing: it looks complete).
pub fn check(game_exe: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let Some(dir) = game_exe.parent() else { return out };
    let Ok(exe) = std::fs::metadata(game_exe) else { return out };
    // Leftovers of a download still going (three folders deep, at most 50 named).
    let mut leftovers = Vec::new();
    let mut stack = vec![(dir.to_path_buf(), 0)];
    while let Some((d, depth)) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else { continue };
        for e in entries.flatten() {
            let path = e.path();
            let Ok(kind) = e.file_type() else { continue };
            if kind.is_dir() && depth < 4 {
                stack.push((path, depth + 1));
            } else if kind.is_file() && unfinished(&e.file_name().to_string_lossy()) && leftovers.len() < 50 {
                leftovers.push(path.strip_prefix(dir).unwrap_or(&path).display().to_string());
            }
        }
    }
    leftovers.sort();
    for l in &leftovers {
        out.push(format!("{l} is a download that hasn't finished: let it finish (in a torrent app, Force Re-Check, then let it reach 100%)"));
    }
    if exe.len() == KNOWN_EXE {
        for (rel, size) in KNOWN {
            let path = dir.join(rel);
            match std::fs::metadata(&path) {
                Err(_) => out.push(format!("{rel} is missing")),
                Ok(m) if m.len() != *size => out.push(format!("{rel} is the wrong size ({} bytes; a complete one is {size}): copy or download it again", m.len())),
                Ok(_) => {}
            }
        }
    } else {
        for rel in MAIN {
            match std::fs::metadata(dir.join(rel)) {
                Err(_) => out.push(format!("{rel} is missing")),
                Ok(m) if m.len() == 0 => out.push(format!("{rel} is empty: copy or download it again")),
                Ok(_) => {}
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unfinished_downloads_are_told_apart() {
        assert!(unfinished("movies.rpf.!ut") && unfinished("movies.rpf.!ut.1") && unfinished("a.rpf.part") && unfinished("x.crdownload") && unfinished("Y.!QB"));
        assert!(!unfinished("movies.rpf") && !unfinished("partial_world.rpf") && !unfinished("layout.xml"));
    }

    #[test]
    fn a_folder_with_a_missing_archive_and_a_leftover_is_reported() {
        let dir = std::env::temp_dir().join(format!("gamefiles-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("game_scarlett_master.exe");
        std::fs::write(&exe, b"not the known build").unwrap();
        for rel in MAIN.iter().filter(|r| **r != "movies.rpf") {
            std::fs::write(dir.join(rel), b"x").unwrap();
        }
        std::fs::write(dir.join("movies.rpf.!ut"), b"x").unwrap();
        let found = check(&exe);
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(found[0].starts_with("movies.rpf.!ut is a download that hasn't finished"));
        assert_eq!(found[1], "movies.rpf is missing");
        let _ = std::fs::remove_dir_all(&dir);
        assert!(KNOWN.len() > 100 && KNOWN.iter().any(|(r, s)| *r == "common.rpf" && *s == 6_642_192));
    }
}
