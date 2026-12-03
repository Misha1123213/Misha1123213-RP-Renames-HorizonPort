// RP Renames for Horizon - a port of HiWord9's RP Renames.
// Original: https://github.com/HiWord9/RPRenames (Fabric).
// Collects CIT renames from resource packs and shows them at the anvil.

use std::io::Read;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

pub const ID: &str = "rp_renames";
pub const VERSION: &str = "0.1.0";

pub const OPTION_KEYS: [(&str, &str); 1] = [("enabled", "Enabled")];

pub fn option(key: &str, value: Option<&String>) -> bool {
    let _ = key;
    value.map(|v| v == "true").unwrap_or(true)
}

// --- session state -----------------------------------------------------------

static STORE: OnceLock<Mutex<Vec<Rename>>> = OnceLock::new();
pub fn store() -> &'static Mutex<Vec<Rename>> {
    STORE.get_or_init(|| Mutex::new(Vec::new()))
}

static RECT: OnceLock<Mutex<Option<[f32; 4]>>> = OnceLock::new();
pub fn rect() -> &'static Mutex<Option<[f32; 4]>> {
    RECT.get_or_init(|| Mutex::new(None))
}

static PANEL: OnceLock<Mutex<Option<[f32; 4]>>> = OnceLock::new();
pub fn panel() -> &'static Mutex<Option<[f32; 4]>> {
    PANEL.get_or_init(|| Mutex::new(None))
}

static SCROLL: OnceLock<Mutex<usize>> = OnceLock::new();
pub fn scroll() -> &'static Mutex<usize> {
    SCROLL.get_or_init(|| Mutex::new(0))
}

static SELECTED: OnceLock<Mutex<Option<usize>>> = OnceLock::new();
pub fn selected() -> &'static Mutex<Option<usize>> {
    SELECTED.get_or_init(|| Mutex::new(None))
}

static PENDING_CHAT: OnceLock<Mutex<Option<String>>> = OnceLock::new();
pub fn pending_chat() -> &'static Mutex<Option<String>> {
    PENDING_CHAT.get_or_init(|| Mutex::new(None))
}

pub static ANVIL_OPEN: AtomicBool = AtomicBool::new(false);
static SCANNED: AtomicBool = AtomicBool::new(false);

// --- the rename data -----------------------------------------------------------

#[derive(Clone)]
pub struct Rename {
    /// e.g. "minecraft:diamond_sword", empty when unknown.
    pub item: String,
    /// The display name (may contain & colour codes).
    pub name: String,
}

pub fn short_item(item: &str) -> String {
    let n = item.rsplit(':').next().unwrap_or(item);
    if n.is_empty() {
        "any".into()
    } else {
        n.replace('_', " ")
    }
}

/// Join Java .properties continuation lines and decode escaped keys/values.
fn property_logical_lines(text: &str) -> Vec<String> {
    let mut result = Vec::new();
    let mut current = String::new();
    let mut continuing = false;
    for raw in text.lines() {
        let line = raw.trim_end_matches('\r');
        let part = if continuing {
            line.trim_start_matches(|c| c == ' ' || c == '\t' || c == '\x0c')
        } else {
            line
        };
        current.push_str(part);
        let slash_count = current.chars().rev().take_while(|&c| c == '\\').count();
        if slash_count % 2 == 1 {
            current.pop();
            continuing = true;
        } else {
            result.push(std::mem::take(&mut current));
            continuing = false;
        }
    }
    if !current.is_empty() {
        result.push(current);
    }
    result
}

fn unescape_property(value: &str) -> String {
    let mut out = String::new();
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('f') => out.push('\x0c'),
            Some('u') => {
                let digits: String = chars.by_ref().take(4).collect();
                if digits.len() == 4 {
                    if let Ok(code) = u32::from_str_radix(&digits, 16) {
                        out.push(char::from_u32(code).unwrap_or('\u{fffd}'));
                    } else {
                        out.push_str("\\u");
                        out.push_str(&digits);
                    }
                } else {
                    out.push_str("\\u");
                    out.push_str(&digits);
                }
            }
            Some(other) => out.push(other),
            None => {}
        }
    }
    out
}

/// Split one logical Java property line. Whitespace can separate key and value
/// just like '=' or ':'; escaped separators remain part of the key/value.
fn split_property(line: &str) -> Option<(String, String)> {
    let line = line.trim_start_matches(|c| c == ' ' || c == '\t' || c == '\x0c');
    if line.is_empty() || line.starts_with('#') || line.starts_with('!') {
        return None;
    }
    // Component-based CIT formats use a colon inside this property key;
    // the '=' after the complete key is the actual key/value separator.
    const COMPONENT_NAME: &str = "components.minecraft:custom_name";
    if let Some(rest) = line.strip_prefix(COMPONENT_NAME) {
        if let Some(value) = rest.strip_prefix('=').or_else(|| {
            rest.strip_prefix(' ').or_else(|| rest.strip_prefix('\t'))
        }) {
            return Some((COMPONENT_NAME.to_string(), unescape_property(value.trim_start())));
        }
    }

    let mut escaped = false;
    let mut split = None;
    for (index, c) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' {
            escaped = true;
        } else if c == '=' || c == ':' || c.is_whitespace() {
            split = Some((index, c));
            break;
        }
    }
    let (index, separator) = split?;
    let key = &line[..index];
    let mut rest = &line[index + separator.len_utf8()..];
    rest = rest.trim_start_matches(|c| c == ' ' || c == '\t' || c == '\x0c');
    if separator != '=' && separator != ':' && (rest.starts_with('=') || rest.starts_with(':')) {
        rest = &rest[1..];
    }
    rest = rest.trim_start_matches(|c| c == ' ' || c == '\t' || c == '\x0c');
    Some((unescape_property(key), unescape_property(rest)))
}

pub fn parse_properties(text: &str) -> Vec<Rename> {
    let mut name: Option<String> = None;
    let mut items: Vec<String> = Vec::new();

    for line in property_logical_lines(text) {
        let Some((key, value)) = split_property(&line) else { continue };
        if key.eq_ignore_ascii_case("nbt.display.Name")
            || key.eq_ignore_ascii_case("components.minecraft:custom_name")
            || key.eq_ignore_ascii_case("name")
        {
            let v = value
                .strip_prefix("ipattern:")
                .or_else(|| value.strip_prefix("pattern:"))
                .or_else(|| value.strip_prefix("iregex:"))
                .or_else(|| value.strip_prefix("regex:"))
                .unwrap_or(&value)
                .trim_matches('"')
                .trim();
            if !v.is_empty() && v != ".*" && v != ".+" && v != "*" {
                name = Some(v.to_string());
            }
        } else if key.eq_ignore_ascii_case("items") || key.eq_ignore_ascii_case("matchItems") {
            for target in value.split(|c: char| c.is_whitespace() || c == ',') {
                if target.is_empty() {
                    continue;
                }
                let normalized = if !target.contains(':') && !target.starts_with('#') {
                    format!("minecraft:{target}")
                } else {
                    target.to_string()
                };
                if !items.contains(&normalized) {
                    items.push(normalized);
                }
            }
        }
    }

    let Some(name) = name else { return Vec::new() };
    if items.is_empty() {
        vec![Rename { item: String::new(), name }]
    } else {
        items.into_iter().map(|item| Rename { item, name: name.clone() }).collect()
    }
}

pub fn parse_renames_txt(text: &str) -> Vec<Rename> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                return None;
            }
            let (item, name) = match line.split_once(';') {
                Some((a, b)) => (a.trim().to_string(), b.trim().to_string()),
                None => (String::new(), line.to_string()),
            };
            if name.is_empty() {
                None
            } else {
                Some(Rename { item, name })
            }
        })
        .collect()
}

// --- resource-pack scanning ----------------------------------------------------

/// Scan both unpacked packs and normal Minecraft .zip resource packs.
/// ZIP entries are read in place: the archive is never extracted to disk.
pub fn scan_packs(packs_dir: &Path, out: &mut Vec<Rename>) {
    let Ok(entries) = std::fs::read_dir(packs_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let assets = path.join("assets");
            if assets.is_dir() {
                scan_pack_assets(&assets, out);
            }
        } else if path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("zip")) {
            scan_zip_pack(&path, out);
        }
    }
}

/// A resource-pack CIT entry must be below
/// assets/<namespace>/{optifine,mcpatcher,citresewn}/cit/.
fn is_cit_properties_path(path: &str) -> bool {
    let parts: Vec<&str> = path.split('/').collect();
    parts.len() >= 5
        && parts[0] == "assets"
        && !parts[1].is_empty()
        && matches!(parts[2], "optifine" | "mcpatcher" | "citresewn")
        && parts[3] == "cit"
        && parts.last().is_some_and(|name| name.ends_with(".properties"))
}

fn scan_zip_pack(path: &Path, out: &mut Vec<Rename>) {
    let Ok(file) = std::fs::File::open(path) else {
        return;
    };
    let Ok(mut archive) = zip::ZipArchive::new(file) else {
        return;
    };

    // Defensive bounds for malformed or unexpectedly large user-supplied packs.
    let entry_count = archive.len().min(50_000);
    for index in 0..entry_count {
        let Ok(mut entry) = archive.by_index(index) else {
            continue;
        };
        if !is_cit_properties_path(entry.name()) {
            continue;
        }

        // CIT property files are tiny. Refuse oversized entries instead of
        // allocating arbitrary amounts of memory from a crafted ZIP archive.
        if entry.size() > 1024 * 1024 {
            continue;
        }
        let mut text = String::new();
        if entry.take(1024 * 1024 + 1).read_to_string(&mut text).is_ok() {
            out.extend(parse_properties(&text));
        }
    }
}

fn scan_pack_assets(assets: &Path, out: &mut Vec<Rename>) {
    let Ok(namespaces) = std::fs::read_dir(assets) else {
        return;
    };
    for ns in namespaces.flatten() {
        let root = ns.path();
        // Common CIT layouts used by OptiFine, MCPatcher and CIT Resewn.
        // Scan each independently because packs may ship more than one layout.
        for rel in [
            Path::new("optifine").join("cit"),
            Path::new("mcpatcher").join("cit"),
            Path::new("citresewn").join("cit"),
        ] {
            walk_dir(&root.join(rel), out);
        }
    }
}

fn walk_dir(dir: &Path, out: &mut Vec<Rename>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            walk_dir(&p, out);
        } else if p.extension().is_some_and(|e| e == "properties") {
            if let Ok(text) = std::fs::read_to_string(&p) {
                out.extend(parse_properties(&text));
            }
        }
    }
}

/// One scan per session: packs next to the config dir, plus the
/// config/rp_renames/renames.txt fallback.
pub fn scan(config_dir: &Path) {
    if SCANNED.swap(true, Ordering::Relaxed) {
        return;
    }
    let mut out = Vec::new();
    if let Some(game_dir) = config_dir.parent() {
        scan_packs(&game_dir.join("resourcepacks"), &mut out);
    }
    let fallback = config_dir.join("rp_renames").join("renames.txt");
    if let Ok(text) = std::fs::read_to_string(&fallback) {
        out.extend(parse_renames_txt(&text));
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then_with(|| a.item.cmp(&b.item)));
    out.dedup_by(|a, b| a.item == b.item && a.name == b.name);
    *store().lock().unwrap() = out;
}

// --- panel geometry ------------------------------------------------------------

pub const PANEL_W: f32 = 110.0;
pub const LINE_H: f32 = 18.0;

/// Panel to the right of the anvil window, or to its left if there is
/// no room. `screen_w` is the GUI width probed from Corners.
pub fn panel_rect(anvil: [f32; 4], screen_w: f32) -> [f32; 4] {
    let h = anvil[3].min(170.0);
    let mut x = anvil[0] + anvil[2] + 8.0;
    if x + PANEL_W > screen_w {
        x = (anvil[0] - PANEL_W - 8.0).max(4.0);
    }
    [x, anvil[1], PANEL_W, h]
}

pub fn inside(rect: [f32; 4], at: [f32; 2]) -> bool {
    at[0] >= rect[0] && at[0] <= rect[0] + rect[2] && at[1] >= rect[1] && at[1] <= rect[1] + rect[3]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_cit_paths_inside_zip_resource_packs() {
        assert!(is_cit_properties_path(
            "assets/minecraft/optifine/cit/weapons/ruby.properties"
        ));
        assert!(is_cit_properties_path(
            "assets/example/citresewn/cit/items/magic.properties"
        ));
        assert!(is_cit_properties_path(
            "assets/minecraft/mcpatcher/cit/legacy.properties"
        ));
        assert!(!is_cit_properties_path("assets/minecraft/textures/item/a.png"));
        assert!(!is_cit_properties_path("pack.mcmeta"));
        assert!(!is_cit_properties_path("assets/minecraft/optifine/random/a.properties"));
    }

    #[test]
    fn parses_optifine_items_and_display_name() {
        let parsed = parse_properties(
            "type=item\nitems=minecraft:diamond_sword\nnbt.display.Name=ipattern:Ruby Blade\n",
        )
        .into_iter()
        .next()
        .expect("valid CIT rename");
        assert_eq!(parsed.item, "minecraft:diamond_sword");
        assert_eq!(parsed.name, "Ruby Blade");
    }

    #[test]
    fn parses_cit_resewn_match_items_and_colon_separator() {
        let parsed = parse_properties(
            "matchItems: minecraft:carrot_on_a_stick\nnbt.display.Name: pattern:Magic Carrot\n",
        )
        .into_iter()
        .next()
        .expect("valid CIT rename");
        assert_eq!(parsed.item, "minecraft:carrot_on_a_stick");
        assert_eq!(parsed.name, "Magic Carrot");
    }

    #[test]
    fn ignores_properties_without_a_concrete_custom_name() {
        assert!(parse_properties("items=minecraft:stick\n").is_empty());
        assert!(parse_properties("nbt.display.Name=.*\n").is_empty());
    }

    #[test]
    fn parses_java_properties_escaped_and_continued_values() {
        let parsed = parse_properties(
            "items=minecraft:diamond_sword\\\n  minecraft:stick\nnbt.display.Name=ipattern:Ruby\\ Blade\n",
        )
        .into_iter()
        .next()
        .expect("continued property");
        assert_eq!(parsed.item, "minecraft:diamond_sword");
        assert_eq!(parsed.name, "Ruby Blade");
    }

    #[test]
    fn parses_java_unicode_escapes_in_custom_names() {
        let parsed = parse_properties(
            "items=minecraft:stick\nnbt.display.Name=pattern:\\u0047low\n",
        )
        .into_iter()
        .next()
        .expect("unicode escaped name");
        assert_eq!(parsed.name, "Glow");
    }


    #[test]
    fn parses_component_custom_name_property_with_colon_in_key() {
        let parsed = parse_properties(
            "items=minecraft:stick\ncomponents.minecraft:custom_name=ipattern:Arcane Stick\n",
        )
        .into_iter()
        .next()
        .expect("component custom name");
        assert_eq!(parsed.name, "Arcane Stick");
    }


    #[test]
    fn normalizes_unqualified_vanilla_item_ids() {
        let parsed = parse_properties(
            "items=diamond_sword\nnbt.display.Name=ipattern:Ruby Blade\n",
        )
        .into_iter()
        .next()
        .expect("vanilla item id");
        assert_eq!(parsed.item, "minecraft:diamond_sword");
    }


    #[test]
    fn expands_multiple_item_targets_from_one_cit_file() {
        let parsed = parse_properties(
            "items=minecraft:diamond_sword minecraft:stick,minecraft:apple\nnbt.display.Name=ipattern:Shared Name\n",
        );
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].item, "minecraft:diamond_sword");
        assert_eq!(parsed[1].item, "minecraft:stick");
        assert_eq!(parsed[2].item, "minecraft:apple");
        assert!(parsed.iter().all(|r| r.name == "Shared Name"));
    }

}
