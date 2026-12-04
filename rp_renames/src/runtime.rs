// RP Renames for Horizon - a port of HiWord9's RP Renames.
// Original: https://github.com/HiWord9/RPRenames (Fabric).
// Collects CIT renames from resource packs and shows them at the anvil.

use std::collections::{HashMap, HashSet};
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

static LAST_INPUT: OnceLock<Mutex<Option<(String, u32, u32)>>> = OnceLock::new();
fn last_input() -> &'static Mutex<Option<(String, u32, u32)>> {
    LAST_INPUT.get_or_init(|| Mutex::new(None))
}

pub static ANVIL_OPEN: AtomicBool = AtomicBool::new(false);
pub static PANEL_MOUSE_DOWN: AtomicBool = AtomicBool::new(false);
static SCANNED: AtomicBool = AtomicBool::new(false);

pub fn reset_scan() {
    SCANNED.store(false, Ordering::Relaxed);
    PANEL_MOUSE_DOWN.store(false, Ordering::Relaxed);
}

// --- the rename data -----------------------------------------------------------

#[derive(Clone)]
pub struct Rename {
    /// e.g. "minecraft:diamond_sword", empty when unknown.
    pub item: String,
    /// Human-readable example name derived from the CIT pattern.
    pub name: String,
    /// Original CIT custom-name pattern (pattern:, regex:, ipattern:, iregex:).
    pub name_pattern: Option<String>,
    /// Original predicates retained for stack matching and preview details.
    pub stack_size: Option<String>,
    pub damage: Option<String>,
    pub enchantment_ids: Option<String>,
    pub enchantment_levels: Option<String>,
    pub description: Option<String>,
    /// CEM entity id for mob renames; CIT entries leave this empty.
    pub entity: Option<String>,
    /// Item shown as the row's preview icon (spawn egg for CEM entries).
    pub preview_item: Option<String>,
}

impl Rename {
    pub fn same_definition(&self, other: &Self) -> bool {
        self.item == other.item
            && self.name == other.name
            && self.name_pattern == other.name_pattern
            && self.stack_size == other.stack_size
            && self.damage == other.damage
            && self.enchantment_ids == other.enchantment_ids
            && self.enchantment_levels == other.enchantment_levels
            && self.description == other.description
            && self.entity == other.entity
    }

    pub fn matches_stack(
        &self,
        stack: &horizon_client::items::ItemStack,
        max_damage: u32,
        item_tags: &std::collections::HashMap<String, std::collections::HashSet<String>>,
    ) -> bool {
        if self.item.starts_with('#') {
            let tag = &self.item[1..];
            if !item_tags.get(tag).is_some_and(|members| members.contains(stack.item.as_ref())) {
                return false;
            }
        } else if !self.item.is_empty() && self.item != stack.item.as_ref() {
            return false;
        }
        if self.stack_size.as_deref().is_some_and(|range| !matches_number_list(range, stack.count)) {
            return false;
        }
        if let Some(range) = self.damage.as_deref() {
            if !matches_damage_list(range, stack.damage, max_damage) {
                return false;
            }
        }
        if let Some(ids) = self.enchantment_ids.as_deref() {
            let Some(data) = stack.extra.as_deref() else {
                return false;
            };
            let matches_enchantment = data.enchantments.iter()
                .chain(data.stored_enchantments.iter())
                .any(|(id, level)| {
                    let id_matches = ids.split(|c: char| c.is_whitespace() || c == ',')
                        .filter(|candidate| !candidate.is_empty())
                        .any(|candidate| {
                            let candidate = if candidate.contains(':') {
                                candidate.to_string()
                            } else {
                                format!("minecraft:{candidate}")
                            };
                            candidate == id.as_ref()
                        });
                    id_matches && self.enchantment_levels.as_deref()
                        .map_or(true, |range| matches_number_list(range, *level))
                });
            if !matches_enchantment {
                return false;
            }
        }
        true
    }

    /// Build the same representative stack the original CIT list previews:
    /// first stack-size/damage/enchantment values from their property ranges.
    pub fn preview_stack(&self, game: &crate::game::Game<'_>) -> horizon_client::items::ItemStack {
        let requested_item = self.preview_item.as_deref().unwrap_or(&self.item);
        let item = if let Some(tag) = requested_item.strip_prefix('#') {
            game.items().item_tags.get(tag)
                .and_then(|members| members.iter().next())
                .map(String::as_str)
                .unwrap_or("minecraft:barrier")
        } else {
            requested_item
        };
        let count = self.stack_size.as_deref()
            .and_then(first_cit_value)
            .and_then(|value| value.parse::<u32>().ok())
            .filter(|count| (1..=64).contains(count))
            .unwrap_or(1);
        let mut stack = horizon_client::items::ItemStack::new(item, count);

        // Feed the selected custom name into the preview stack so Horizon's
        // normal item-model resolver evaluates the same component predicate
        // that the resource pack uses in-game.
        if self.name_pattern.as_deref().is_some_and(|pattern| pattern.starts_with("vanilla-component:")) {
            stack.data_mut().custom_name = Some(horizon_world::nbt::Tag::String(self.name.as_str().into()));
        }

        if self.entity.is_none() {
            let max_damage = game.items().get(&stack.item).map_or(0, |info| info.max_damage);
            if let Some(damage) = self.damage.as_deref()
                .and_then(|value| preview_damage_value(value, max_damage))
            {
                stack.damage = damage;
            }
            if let Some(id) = self.enchantment_ids.as_deref().and_then(first_cit_value) {
                if !id.is_empty() {
                    let id = if id.contains(':') { id.to_string() } else { format!("minecraft:{id}") };
                    let level = self.enchantment_levels.as_deref()
                        .and_then(first_cit_value)
                        .and_then(|value| value.parse::<u32>().ok())
                        .filter(|level| *level > 0)
                        .unwrap_or(1);
                    stack.data_mut().enchantments.push((std::sync::Arc::from(id), level));
                }
            }
        }
        stack
    }
}

fn first_cit_value(value: &str) -> Option<&str> {
    let first = value.split(|c: char| c.is_whitespace() || c == ',').next()?;
    let first = first.split_once('-').map_or(first, |(minimum, _)| minimum);
    (!first.is_empty()).then_some(first)
}

fn preview_damage_value(range: &str, max_damage: u32) -> Option<u32> {
    let first = range.split(|c: char| c.is_whitespace() || c == ',').next()?;
    if let Some((minimum, maximum)) = first.split_once('-') {
        if minimum.ends_with('%') || maximum.ends_with('%') {
            parse_percent_or_number(minimum, max_damage)
        } else {
            minimum.parse::<u32>().ok()
        }
    } else {
        parse_damage_value(first, max_damage)
    }
}

fn parse_damage_value(value: &str, max_damage: u32) -> Option<u32> {
    if let Some(percent) = value.strip_suffix('%') {
        Some(max_damage.saturating_mul(percent.parse::<u32>().ok()?) / 100)
    } else {
        value.parse::<u32>().ok()
    }
}

fn parse_percent_or_number(value: &str, max_damage: u32) -> Option<u32> {
    let value = value.strip_suffix('%').unwrap_or(value);
    Some(max_damage.saturating_mul(value.parse::<u32>().ok()?) / 100)
}

fn matches_damage_list(list: &str, damage: u32, max_damage: u32) -> bool {
    list.split(|c: char| c.is_whitespace() || c == ',')
        .filter(|part| !part.is_empty())
        .any(|part| {
            if let Some((min, max)) = part.split_once('-') {
                let percent_range = min.ends_with('%') || max.ends_with('%');
                let lower = if min.is_empty() {
                    Some(0)
                } else if percent_range {
                    parse_percent_or_number(min, max_damage)
                } else {
                    min.parse::<u32>().ok()
                };
                let upper = if max.is_empty() {
                    None
                } else if percent_range {
                    parse_percent_or_number(max, max_damage)
                } else {
                    max.parse::<u32>().ok()
                };
                lower.is_some_and(|lo| damage >= lo)
                    && upper.map_or(true, |hi| damage <= hi)
            } else {
                parse_damage_value(part, max_damage).is_some_and(|n| damage == n)
            }
        })
}

fn matches_number_list(list: &str, value: u32) -> bool {
    list.split(|c: char| c.is_whitespace() || c == ',')
        .filter(|part| !part.is_empty())
        .any(|part| {
            if let Some((min, max)) = part.split_once('-') {
                let lower = if min.is_empty() { Some(0) } else { min.parse::<u32>().ok() };
                let upper = if max.is_empty() { None } else { max.parse::<u32>().ok() };
                lower.is_some_and(|lo| value >= lo)
                    && upper.map_or(true, |hi| value <= hi)
            } else {
                part.parse::<u32>().is_ok_and(|n| value == n)
            }
        })
}

/// Current list for the anvil input stack, using Horizon's synced menu view.
pub fn current_renames(game: &crate::game::Game<'_>) -> Vec<Rename> {
    let all = store().lock().unwrap().clone();
    let input = game
        .native_menu_stacks()
        .and_then(|mut slots| slots.drain(..).next().flatten());
    let signature = input.as_ref().map(|stack| {
        (stack.item.to_string(), stack.count, stack.damage)
    });
    let mut previous = last_input().lock().unwrap();
    if *previous != signature {
        *previous = signature;
        *selected().lock().unwrap() = None;
        *scroll().lock().unwrap() = 0;
    }
    drop(previous);
    match input {
        Some(stack) => {
            let items = game.items();
            let max_damage = items.get(&stack.item).map_or(0, |info| info.max_damage);
            all.into_iter()
                .filter(|rename| rename.matches_stack(&stack, max_damage, &items.item_tags))
                .collect()
        },
        None => all,
    }
}

/// Java Properties.load(InputStream) decodes raw bytes as ISO-8859-1 before
/// applying backslash escapes. Match that behavior instead of requiring UTF-8.
fn read_small_asset(path: &Path) -> Option<Vec<u8>> {
    let metadata = std::fs::metadata(path).ok()?;
    if metadata.len() > 1024 * 1024 {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    (bytes.len() <= 1024 * 1024).then_some(bytes)
}

fn decode_properties_bytes(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| char::from(*byte)).collect()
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

fn regex_example(pattern: &str) -> String {
    let chars: Vec<char> = pattern.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '^' | '$' => i += 1,
            '.' if chars.get(i + 1) == Some(&'*') => i += 2,
            '.' if chars.get(i + 1) == Some(&'+') => {
                out.push('_');
                i += 2;
            }
            '.' => {
                out.push('_');
                i += 1;
            }
            '\\' => {
                i += 1;
                if let Some(c) = chars.get(i).copied() {
                    out.push(match c {
                        'd' => '0',
                        'D' => 'A',
                        'w' => 'a',
                        'W' => '!',
                        's' => ' ',
                        'S' => 'a',
                        other => other,
                    });
                    i += 1;
                }
            }
            '[' => {
                i += 1;
                let negated = chars.get(i) == Some(&'^');
                if negated { i += 1; }
                let first = chars.get(i).copied().unwrap_or('_');
                let chosen = if negated && first == 'a' { 'b' } else if negated { 'a' } else { first };
                out.push(chosen);
                while i < chars.len() && chars[i] != ']' { i += 1; }
                if i < chars.len() { i += 1; }
            }
            '(' => {
                i += 1;
                let start = i;
                let mut depth = 1usize;
                while i < chars.len() && depth > 0 {
                    match chars[i] {
                        '(' => depth += 1,
                        ')' => depth -= 1,
                        _ => {}
                    }
                    if depth > 0 { i += 1; }
                }
                let group: String = chars[start..i].iter().copied().collect();
                out.push_str(&regex_example(&group));
                if i < chars.len() { i += 1; }
            }
            '|' => break,
            '*' | '?' => {
                out.pop();
                i += 1;
            }
            '+' => i += 1,
            '{' => {
                i += 1;
                let start = i;
                while i < chars.len() && chars[i] != '}' { i += 1; }
                let bounds: String = chars[start..i].iter().collect();
                let minimum = bounds.split(',').next().unwrap_or("").parse::<usize>().unwrap_or(1);
                if let Some(last) = out.chars().last() {
                    for _ in 1..minimum.min(16) { out.push(last); }
                }
                if i < chars.len() { i += 1; }
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

fn display_name_from_pattern(pattern: &str) -> String {
    if let Some(value) = pattern.strip_prefix("ipattern:").or_else(|| pattern.strip_prefix("pattern:")) {
        value.replace('*', "").replace('?', "_")
    } else if let Some(value) = pattern.strip_prefix("iregex:").or_else(|| pattern.strip_prefix("regex:")) {
        regex_example(value)
    } else {
        pattern.to_string()
    }
}

pub fn parse_properties(text: &str) -> Vec<Rename> {
    let mut name_pattern: Option<String> = None;
    let mut match_items: Option<String> = None;
    let mut items: Option<String> = None;
    let mut stack_size = None;
    let mut damage = None;
    let mut enchantment_ids = None;
    let mut enchantment_levels = None;
    let mut description = None;

    for line in property_logical_lines(text) {
        let Some((key, value)) = split_property(&line) else { continue };
        if key.eq_ignore_ascii_case("nbt.display.Name")
            || key.eq_ignore_ascii_case("components.minecraft:custom_name")
            || key.eq_ignore_ascii_case("components.custom_name")
            || key.eq_ignore_ascii_case("name")
        {
            if !value.is_empty() && value != ".*" && value != ".+" && value != "*" {
                name_pattern = Some(value);
            }
        } else if key.eq_ignore_ascii_case("matchItems") {
            match_items = Some(value);
        } else if key.eq_ignore_ascii_case("items") {
            items = Some(value);
        } else if key.eq_ignore_ascii_case("stackSize") {
            stack_size = Some(value);
        } else if key.eq_ignore_ascii_case("damage") {
            damage = Some(value);
        } else if key.eq_ignore_ascii_case("enchantmentIDs") {
            enchantment_ids = Some(value);
        } else if key.eq_ignore_ascii_case("enchantmentLevels") {
            enchantment_levels = Some(value);
        } else if key.eq_ignore_ascii_case("$rprenames.description")
            || key.eq_ignore_ascii_case("$rpr.description")
            || key.eq_ignore_ascii_case("$description")
        {
            description = Some(value);
        }
    }

    let Some(pattern) = name_pattern else { return Vec::new() };
    let display_name = display_name_from_pattern(&pattern);
    let targets = match_items.or(items).unwrap_or_default();
    let mut parsed_items = Vec::new();
    for target in targets.split(|c: char| c.is_whitespace() || c == ',') {
        if target.is_empty() || target == "air" || target == "minecraft:air" {
            continue;
        }
        let normalized = if target.starts_with('#') && !target[1..].contains(':') {
            format!("#minecraft:{}", &target[1..])
        } else if !target.contains(':') && !target.starts_with('#') {
            format!("minecraft:{target}")
        } else {
            target.to_string()
        };
        if !parsed_items.contains(&normalized) {
            parsed_items.push(normalized);
        }
    }

    if parsed_items.is_empty() {
        return Vec::new();
    }

    parsed_items.into_iter().map(|item| {
        let preview_item = Some(item.clone());
        Rename {
            item,
            name: display_name.clone(),
            name_pattern: Some(pattern.clone()),
            stack_size: stack_size.clone(),
            damage: damage.clone(),
            enchantment_ids: enchantment_ids.clone(),
            enchantment_levels: enchantment_levels.clone(),
            description: description.clone(),
            entity: None,
            preview_item,
        }
    }).collect()
}

/// Convert a JSON text component into a readable name for the rename catalogue.
/// Resource-pack item definitions may encode custom names as either plain
/// strings or structured Minecraft text components.
fn plain_text_component(value: &serde_json::Value) -> Option<String> {
    match value {
        serde_json::Value::String(text) => Some(text.clone()),
        serde_json::Value::Array(parts) => {
            let mut text = String::new();
            for part in parts {
                text.push_str(&plain_text_component(part)?);
            }
            Some(text)
        }
        serde_json::Value::Object(map) => {
            if let Some(text) = map.get("text").and_then(serde_json::Value::as_str) {
                let mut result = text.to_string();
                if let Some(extra) = map.get("extra").and_then(serde_json::Value::as_array) {
                    for part in extra {
                        result.push_str(&plain_text_component(part)?);
                    }
                }
                Some(result)
            } else if let Some(key) = map.get("translate").and_then(serde_json::Value::as_str) {
                // Keep the translation key visible rather than silently dropping
                // a name that cannot be localized without Minecraft's language table.
                Some(key.to_string())
            } else {
                None
            }
        }
        _ => None,
    }
}

fn vanilla_name_value(value: &serde_json::Value) -> Option<String> {
    plain_text_component(value).filter(|name| !name.trim().is_empty())
}

fn push_vanilla_item_rename(
    item: &str,
    name: String,
    predicate: &str,
    out: &mut Vec<Rename>,
) {
    let normalized_item = if item.contains(':') {
        item.to_string()
    } else {
        format!("minecraft:{item}")
    };
    let pattern = format!("vanilla-component:{predicate}:{name}");
    out.push(Rename {
        item: normalized_item.clone(),
        name,
        name_pattern: Some(pattern),
        stack_size: None,
        damage: None,
        enchantment_ids: None,
        enchantment_levels: None,
        description: None,
        entity: None,
        preview_item: Some(normalized_item),
    });
}

/// Walk an item-model definition and extract names selected by editable
/// custom-name component predicates. This is intentionally generic: it does
/// not depend on a particular pack's item IDs, model names, or directory layout.
fn collect_vanilla_item_model_names(
    value: &serde_json::Value,
    item: &str,
    out: &mut Vec<Rename>,
) {
    let Some(map) = value.as_object() else {
        if let Some(array) = value.as_array() {
            for child in array {
                collect_vanilla_item_model_names(child, item, out);
            }
        }
        return;
    };

    let model_type = map.get("type").and_then(serde_json::Value::as_str).unwrap_or("");
    if model_type == "minecraft:condition"
        && map.get("property").and_then(serde_json::Value::as_str) == Some("minecraft:component")
        && map.get("predicate").and_then(serde_json::Value::as_str) == Some("minecraft:custom_name")
        && map.contains_key("on_true")
    {
        if let Some(name) = map.get("value").and_then(vanilla_name_value) {
            push_vanilla_item_rename(item, name, "minecraft:custom_name", out);
        }
    }

    if model_type == "minecraft:select"
        && map.get("property").and_then(serde_json::Value::as_str) == Some("minecraft:component")
        && map.get("component").and_then(serde_json::Value::as_str) == Some("minecraft:custom_name")
    {
        if let Some(cases) = map.get("cases").and_then(serde_json::Value::as_array) {
            for case in cases {
                let Some(case_map) = case.as_object() else { continue };
                let Some(when) = case_map.get("when") else { continue };
                let values: Vec<&serde_json::Value> = match when {
                    serde_json::Value::Array(values) => values.iter().collect(),
                    value => vec![value],
                };
                for value in values {
                    if let Some(name) = vanilla_name_value(value) {
                        push_vanilla_item_rename(item, name, "minecraft:custom_name", out);
                    }
                }
            }
        }
    }

    // Nested model branches (fallbacks, cases, composites and range dispatch)
    // can contain further conditions. Recurse through the complete JSON tree.
    for child in map.values() {
        collect_vanilla_item_model_names(child, item, out);
    }
}

fn item_id_from_definition_path(path: &str) -> Option<String> {
    let parts: Vec<&str> = path.split('/').collect();
    if parts.len() < 4 || parts[0] != "assets" || parts[2] != "items" {
        return None;
    }
    let file = parts.last()?.strip_suffix(".json")?;
    if file.is_empty() {
        return None;
    }
    let relative = parts[3..parts.len() - 1]
        .iter()
        .chain(std::iter::once(&file))
        .copied()
        .collect::<Vec<_>>()
        .join("/");
    Some(format!("{}:{}", parts[1], relative))
}

fn is_vanilla_item_definition_path(path: &str) -> bool {
    item_id_from_definition_path(path).is_some()
}

fn parse_vanilla_item_definition(path: &str, bytes: &[u8]) -> Vec<Rename> {
    let Some(item) = item_id_from_definition_path(path) else {
        return Vec::new();
    };
    let Ok(json) = serde_json::from_slice::<serde_json::Value>(bytes) else {
        return Vec::new();
    };
    let mut result = Vec::new();
    collect_vanilla_item_model_names(&json, &item, &mut result);
    result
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
                let preview_item = if item.is_empty() { None } else { Some(item.clone()) };
                Some(Rename {
                    item,
                    name,
                    name_pattern: None,
                    stack_size: None,
                    damage: None,
                    enchantment_ids: None,
                    enchantment_levels: None,
                    description: None,
                    entity: None,
                    preview_item,
                })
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
    let mut seen_paths = HashSet::new();
    let mut cem_variants = HashMap::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let assets = path.join("assets");
            if assets.is_dir() {
                scan_pack_assets(&assets, out, &mut seen_paths, &mut cem_variants);
            }
        } else if path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("zip")) {
            scan_zip_pack(&path, out, &mut seen_paths, &mut cem_variants);
        }
    }
}

/// Minecraft stores enabled packs in options.txt from lowest to highest priority.
fn parse_active_resource_pack_ids(options: &str) -> Option<Vec<String>> {
    let line = options.lines().find(|line| line.starts_with("resourcePacks:"))?;
    let (_, value) = line.split_once(':')?;
    serde_json::from_str::<Vec<String>>(value.trim()).ok()
}

/// Scan only enabled resource packs, highest priority first. The first pack
/// providing a given asset path wins, just as Minecraft's resource manager does.
fn scan_active_packs(game_dir: &Path, out: &mut Vec<Rename>) {
    let packs_dir = game_dir.join("resourcepacks");
    let options = std::fs::read_to_string(game_dir.join("options.txt")).ok();
    let selected = options.as_deref().and_then(parse_active_resource_pack_ids);
    let Some(selected) = selected else {
        // Older/custom installations may not have a readable options.txt.
        // Keep a useful fallback instead of silently disabling the catalogue.
        scan_packs(&packs_dir, out);
        return;
    };

    let mut seen_paths = HashSet::new();
    let mut cem_variants = HashMap::new();
    for id in selected.iter().rev() {
        let Some(name) = id.strip_prefix("file/") else {
            continue;
        };
        let path = packs_dir.join(name);
        if path.is_dir() {
            let assets = path.join("assets");
            if assets.is_dir() {
                scan_pack_assets(&assets, out, &mut seen_paths, &mut cem_variants);
            }
        } else if path.is_file() && path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("zip")) {
            scan_zip_pack(&path, out, &mut seen_paths, &mut cem_variants);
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

fn is_cem_properties_path(path: &str) -> bool {
    path.ends_with(".properties")
        && (path.contains("/optifine/random/entity/")
            || path.contains("/optifine/mob/")
            || path.contains("/etf/random/entity/")
            || path.contains("/textures/entity/"))
}

fn cem_entity_from_path(path: &str) -> Option<String> {
    let parts: Vec<&str> = path.split('/').collect();
    let index = parts.iter().position(|part| *part == "entity")
        .or_else(|| parts.iter().position(|part| *part == "mob"))?;
    let folder = *parts.get(index + 1)?;
    let last = *parts.last()?;
    let file = last.strip_suffix(".properties").unwrap_or(last);
    let model = if parts[index] == "mob" || folder.ends_with(".properties") { file } else { folder };
    // Some ETF/EMF packs keep variant-specific entity properties below a
    // shared folder (notably horse/horse_skeleton.properties).
    let entity = match (model, file) {
        ("horse", "horse_skeleton" | "skeleton_horse") => "skeleton_horse",
        ("horse", "horse_zombie" | "zombie_horse") => "zombie_horse",
        ("horse_skeleton", "horse_skeleton" | "skeleton_horse") => "skeleton_horse",
        ("horse_zombie", "horse_zombie" | "zombie_horse") => "zombie_horse",
        ("skeleton_horse", _) => "skeleton_horse",
        ("zombie_horse", _) => "zombie_horse",
        ("horse", _) => "horse",
        ("bear", _) => "polar_bear",
        ("fish", _) => match file {
            "cod" => "cod",
            "salmon" => "salmon",
            "pufferfish" | "puffer_fish_big" | "puffer_fish_medium" | "puffer_fish_small" => "pufferfish",
            "tropical_a" | "tropical_b" | "tropical_fish_a" | "tropical_fish_b" => "tropical_fish",
            _ => folder,
        },
        ("skeleton", _) => match file {
            "bogged" => "bogged",
            "stray" => "stray",
            "parched" => "parched",
            _ => "skeleton",
        },
        ("zombie", _) => match file {
            "drowned" => "drowned",
            "husk" => "husk",
            "zombie_villager" => "zombie_villager",
            _ => "zombie",
        },
        ("piglin", _) => match file {
            "zombified_piglin" => "zombified_piglin",
            "piglin_brute" => "piglin_brute",
            _ => "piglin",
        },
        ("cat", "ocelot") => "ocelot",
        ("cow", name) if name.contains("mooshroom") => "mooshroom",
        ("cow", _) => "cow",
        ("puffer_fish_big" | "puffer_fish_medium" | "puffer_fish_small", _) => "pufferfish",
        ("tropical_fish_a" | "tropical_fish_b", _) => "tropical_fish",
        ("creeper_charge" | "creeper_armor", _) => "creeper",
        ("cat_collar", _) => "cat",
        ("wolf_collar", _) => "wolf",
        ("sheep_wool", _) => "sheep",
        (other, _) => other,
    };
    Some(format!("minecraft:{entity}"))
}

fn cem_preview_item(entity: &str) -> String {
    match entity {
        "minecraft:armor_stand"
        | "minecraft:bat"
        | "minecraft:elder_guardian"
        | "minecraft:ender_dragon"
        | "minecraft:giant"
        | "minecraft:horse"
        | "minecraft:skeleton_horse"
        | "minecraft:zombie_horse"
        | "minecraft:minecart"
        | "minecraft:donkey"
        | "minecraft:mule"
        | "minecraft:llama"
        | "minecraft:trader_llama"
        | "minecraft:tadpole"
        | "minecraft:illusioner"
        | "minecraft:iron_golem"
        | "minecraft:snow_golem"
        | "minecraft:wither" => "minecraft:name_tag".into(),
        _ => format!("{}_spawn_egg", entity),
    }
}

/// Split ETF's names.N value while preserving spaces inside quoted names.
fn split_quoted_values(value: &str) -> Vec<String> {
    let mut values = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut escaped = false;
    for ch in value.chars() {
        if escaped {
            current.push(ch);
            escaped = false;
        } else if ch == '\\' && quoted {
            current.push(ch);
            escaped = true;
        } else if ch == '"' {
            quoted = !quoted;
        } else if ch.is_whitespace() && !quoted {
            if !current.is_empty() {
                values.push(std::mem::take(&mut current));
            }
        } else {
            current.push(ch);
        }
    }
    if !current.is_empty() {
        values.push(current);
    }
    values.into_iter().map(|name| unescape_property(&name)).collect()
}

fn parse_cem_properties(text: &str, entity: &str) -> Vec<Rename> {
    let mut skins = Vec::new();
    for line in property_logical_lines(text) {
        let Some((key, value)) = split_property(&line) else { continue };
        if let Some(index) = key.strip_prefix("skins.").or_else(|| key.strip_prefix("textures.")) {
            if !value.is_empty() {
                skins.push((index.to_string(), value));
            }
        }
    }

    let mut result = Vec::new();
    let mut seen_rules: Vec<(Option<String>, String)> = Vec::new();
    for line in property_logical_lines(text) {
        let Some((key, value)) = split_property(&line) else { continue };
        let (index, multiple) = if let Some(index) = key.strip_prefix("name.") {
            (index, false)
        } else if let Some(index) = key.strip_prefix("names.") {
            (index, true)
        } else {
            continue;
        };
        if value.is_empty() {
            continue;
        }
        let skin = skins.iter()
            .find(|(skin_index, _)| skin_index == index)
            .map(|(_, skin)| skin.clone());
        let names = if multiple {
            split_quoted_values(&value)
        } else {
            vec![value.trim_matches('"').to_string()]
        };
        for pattern in names.into_iter().filter(|name| !name.is_empty()) {
            let rule = (skin.clone(), pattern.clone());
            if seen_rules.contains(&rule) {
                continue;
            }
            seen_rules.push(rule);
            result.push(Rename {
                item: "minecraft:name_tag".into(),
                name: display_name_from_pattern(&pattern),
                name_pattern: Some(pattern),
                stack_size: None,
                damage: None,
                enchantment_ids: None,
                enchantment_levels: None,
                description: None,
                entity: Some(entity.to_string()),
                preview_item: Some(cem_preview_item(entity)),
            });
        }
    }
    result
}

/// Collect OptiFine CEM texture paths from model JSON. CEM models can
/// reference nested .jpm files; scanning every JSON model in optifine/cem
/// also handles packs that split geometry across several files.
fn collect_cem_textures(value: &serde_json::Value, out: &mut Vec<String>) {
    match value {
        serde_json::Value::Object(map) => {
            for (key, child) in map {
                if key == "texture" {
                    if let Some(texture) = child.as_str() {
                        let texture = texture.strip_prefix("minecraft:").unwrap_or(texture);
                        let texture = texture.trim_start_matches("./").trim_start_matches('/');
                        let texture = texture.strip_suffix(".png").unwrap_or(texture);
                        let texture = texture.strip_prefix("textures/entity/").unwrap_or(texture);
                        if !texture.is_empty() && !out.iter().any(|existing| existing == texture) {
                            out.push(texture.to_string());
                        }
                    }
                }
                collect_cem_textures(child, out);
            }
        }
        serde_json::Value::Array(items) => {
            for child in items {
                collect_cem_textures(child, out);
            }
        }
        _ => {}
    }
}

fn cem_entity_from_model_name(model: &str) -> Option<String> {
    let filename = model.rsplit('/').next()?;
    let model = filename.strip_suffix(".jem").unwrap_or(filename);
    let entity = match model {
        "bear" => "polar_bear",
        "horse_skeleton" => "skeleton_horse",
        "horse_zombie" => "zombie_horse",
        "horse_black" | "horse_brown" | "horse_chestnut" | "horse_creamy" | "horse_darkbrown"
        | "horse_gray" | "horse_markings_white" | "horse_white" => "horse",
        "zombie_pigman" | "pig_zombie" | "zombified_piglin" => "zombified_piglin",
        "puffer_fish" | "pufferfish" | "puffer_fish_big" | "puffer_fish_medium" | "puffer_fish_small" => "pufferfish",
        "tropical_fish" | "tropical_fish_a" | "tropical_fish_b" => "tropical_fish",
        "mooshroom" | "brown_mooshroom" | "red_mooshroom" => "mooshroom",
        "snowman" | "snow_golem" => "snow_golem",
        "enderdragon" | "ender_dragon" => "ender_dragon",
        "creeper_charge" | "creeper_armor" => "creeper",
        "sheep_wool" => "sheep",
        "cat_collar" => "cat",
        "wolf_collar" => "wolf",
        "wither_armor" => "wither",
        other => other,
    };
    Some(format!("minecraft:{entity}"))
}

fn cem_model_variants(properties: &str, model_base: &str) -> HashMap<String, String> {
    let Some(entity) = cem_entity_from_model_name(&format!("{model_base}.jem")) else {
        return HashMap::new();
    };
    let mut variants = HashMap::new();
    for line in property_logical_lines(properties) {
        let Some((key, value)) = split_property(&line) else { continue };
        if !key.starts_with("models.") {
            continue;
        }
        for index in value.split(|c: char| c.is_whitespace() || c == ',') {
            let Ok(index) = index.parse::<u32>() else { continue };
            if index == 0 {
                continue;
            }
            let suffix = if index == 1 { String::new() } else { index.to_string() };
            variants.insert(format!("{model_base}{suffix}.jem"), entity.clone());
        }
    }
    variants
}

fn collect_cem_model_json(
    cem_root: &Path,
    json: &serde_json::Value,
    visited: &mut HashSet<String>,
    textures: &mut Vec<String>,
) {
    match json {
        serde_json::Value::Object(map) => {
            for (key, child) in map {
                if key == "model" {
                    if let Some(model_ref) = child.as_str() {
                        if model_ref.ends_with(".jpm") {
                            let relative = model_ref.strip_prefix("optifine/cem/").unwrap_or(model_ref);
                            let relative = Path::new(relative.trim_start_matches("./"));
                            if !relative.components().any(|part| matches!(part, std::path::Component::ParentDir | std::path::Component::RootDir | std::path::Component::Prefix(_))) {
                                let model_path = cem_root.join(relative);
                                let key = model_path.to_string_lossy().to_string();
                                if !visited.contains(&key) {
                                    if let Some(bytes) = read_small_asset(&model_path) {
                                        visited.insert(key);
                                        if let Ok(model_json) = serde_json::from_slice::<serde_json::Value>(&bytes) {
                                            collect_cem_textures(&model_json, textures);
                                            collect_cem_model_json(cem_root, &model_json, visited, textures);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                collect_cem_model_json(cem_root, child, visited, textures);
            }
        }
        serde_json::Value::Array(items) => {
            for child in items {
                collect_cem_model_json(cem_root, child, visited, textures);
            }
        }
        _ => {}
    }
}

fn collect_cem_model_json_from_map(
    cem_root: &str,
    json: &serde_json::Value,
    files: &HashMap<String, Vec<u8>>,
    visited: &mut HashSet<String>,
    textures: &mut Vec<String>,
) {
    match json {
        serde_json::Value::Object(map) => {
            for (key, child) in map {
                if key == "model" {
                    if let Some(model_ref) = child.as_str() {
                        if model_ref.ends_with(".jpm") {
                            // OptiFine accepts paths relative to the CEM root
                            // and paths prefixed with optifine/cem/. Normalize
                            // both that prefix and ./ before ZIP lookup.
                            let normalized = model_ref
                                .strip_prefix("optifine/cem/")
                                .unwrap_or(model_ref)
                                .trim_start_matches("./");
                            let relative = Path::new(normalized);
                            if !relative.components().any(|part| matches!(
                                part,
                                std::path::Component::ParentDir
                                    | std::path::Component::RootDir
                                    | std::path::Component::Prefix(_)
                            )) {
                                let model_path = format!("{cem_root}/{normalized}");
                                if !visited.contains(&model_path) {
                                    if let Some(bytes) = files.get(&model_path) {
                                        visited.insert(model_path);
                                        if let Ok(model_json) = serde_json::from_slice::<serde_json::Value>(bytes) {
                                            collect_cem_textures(&model_json, textures);
                                            collect_cem_model_json_from_map(
                                                cem_root,
                                                &model_json,
                                                files,
                                                visited,
                                                textures,
                                            );
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                collect_cem_model_json_from_map(cem_root, child, files, visited, textures);
            }
        }
        serde_json::Value::Array(items) => {
            for child in items {
                collect_cem_model_json_from_map(cem_root, child, files, visited, textures);
            }
        }
        _ => {}
    }
}

fn parse_cem_model_textures(
    cem_root: &Path,
    model_path: &Path,
    entity_override: Option<&str>,
    out: &mut Vec<Rename>,
    seen_paths: &mut HashSet<String>,
    pack_cem_paths: &mut HashSet<String>,
) {
    let Some(bytes) = read_small_asset(model_path) else { return };
    let Ok(json) = serde_json::from_slice::<serde_json::Value>(&bytes) else { return };
    let Some(relative) = model_path.strip_prefix(cem_root).ok().and_then(|p| p.to_str()) else { return };
    let relative = relative.replace('\\', "/");
    let entity = entity_override.map(str::to_string)
        .or_else(|| cem_entity_from_model_name(&relative));
    let Some(entity) = entity else { return };
    let mut textures = Vec::new();
    let mut visited = HashSet::new();
    collect_cem_textures(&json, &mut textures);
    collect_cem_model_json(cem_root, &json, &mut visited, &mut textures);

    for texture in textures {
        let mut file_names = vec![format!("{texture}.properties")];
        if let Some(last) = texture.rsplit('/').next() {
            let fallback = format!("{last}.properties");
            if !file_names.contains(&fallback) {
                file_names.push(fallback);
            }
        }
        for base in ["optifine/random/entity", "optifine/mob"] {
            let Some(namespace_root) = cem_root.parent().and_then(Path::parent) else { continue };
            for file_name in &file_names {
                let properties_path = namespace_root.join(base).join(file_name);
                if !properties_path.is_file() {
                    continue;
                }
                let namespace = namespace_root.file_name().and_then(|name| name.to_str()).unwrap_or("");
                let virtual_path = format!("assets/{namespace}/{base}/{file_name}");
                if seen_paths.contains(&virtual_path) && !pack_cem_paths.contains(&virtual_path) {
                    continue;
                }
                if let Some(bytes) = read_small_asset(&properties_path) {
                    seen_paths.insert(virtual_path.clone());
                    pack_cem_paths.insert(virtual_path);
                    out.extend(parse_cem_properties(&decode_properties_bytes(&bytes), &entity));
                }
            }
        }
    }
}

fn scan_cem_models(
    assets: &Path,
    out: &mut Vec<Rename>,
    seen_paths: &mut HashSet<String>,
    cem_variants: &mut HashMap<String, String>,
) {
    let cem_root = assets.join("optifine/cem");
    if !cem_root.is_dir() {
        return;
    }
    let namespace = assets.file_name().and_then(|name| name.to_str()).unwrap_or("");

    fn collect_variants(
        cem_root: &Path,
        dir: &Path,
        namespace: &str,
        variants: &mut HashMap<String, String>,
    ) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                collect_variants(cem_root, &path, namespace, variants);
            } else if path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("properties")) {
                let Some(relative) = path.strip_prefix(cem_root).ok().and_then(|p| p.to_str()) else {
                    continue;
                };
                let relative = relative.replace('\\', "/");
                let Some(model_base) = relative.strip_suffix(".properties") else { continue };
                if let Some(bytes) = read_small_asset(&path) {
                    let properties = decode_properties_bytes(&bytes);
                    for (variant, entity) in cem_model_variants(&properties, model_base) {
                        variants.entry(format!("assets/{namespace}/optifine/cem/{variant}"))
                            .or_insert(entity);
                    }
                }
            }
        }
    }
    collect_variants(&cem_root, &cem_root, namespace, cem_variants);

    let mut pack_cem_paths = HashSet::new();
    fn walk(
        cem_root: &Path,
        dir: &Path,
        namespace: &str,
        variants: &HashMap<String, String>,
        out: &mut Vec<Rename>,
        seen_paths: &mut HashSet<String>,
        pack_cem_paths: &mut HashSet<String>,
    ) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(cem_root, &path, namespace, variants, out, seen_paths, pack_cem_paths);
            } else if path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("jem")) {
                let Some(relative) = path.strip_prefix(cem_root).ok().and_then(|p| p.to_str()) else {
                    continue;
                };
                let relative = relative.replace('\\', "/");
                let virtual_path = format!("assets/{namespace}/optifine/cem/{relative}");
                if !seen_paths.contains(&virtual_path) && read_small_asset(&path).is_some() {
                    seen_paths.insert(virtual_path.clone());
                    parse_cem_model_textures(
                        cem_root,
                        &path,
                        variants.get(&virtual_path).map(String::as_str),
                        out,
                        seen_paths,
                        pack_cem_paths,
                    );
                }
            }
        }
    }
    walk(&cem_root, &cem_root, namespace, cem_variants, out, seen_paths, &mut pack_cem_paths);
}

fn scan_cem_dir(
    dir: &Path,
    virtual_dir: &str,
    out: &mut Vec<Rename>,
    seen_paths: &mut HashSet<String>,
) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        let virtual_path = format!("{virtual_dir}/{name}");
        if path.is_dir() {
            scan_cem_dir(&path, &virtual_path, out, seen_paths);
        } else if path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("properties"))
            && is_cem_properties_path(&virtual_path)
        {
            if let Some(entity) = cem_entity_from_path(&virtual_path) {
                if let Some(bytes) = read_small_asset(&path) {
                    if seen_paths.insert(virtual_path.clone()) {
                        let text = decode_properties_bytes(&bytes);
                        out.extend(parse_cem_properties(&text, &entity));
                    }
                }
            }
        }
    }
}

fn scan_vanilla_item_dir(
    dir: &Path,
    virtual_dir: &str,
    out: &mut Vec<Rename>,
    seen_paths: &mut HashSet<String>,
) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        let virtual_path = format!("{virtual_dir}/{name}");
        if path.is_dir() {
            scan_vanilla_item_dir(&path, &virtual_path, out, seen_paths);
        } else if path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
            && is_vanilla_item_definition_path(&virtual_path)
        {
            if let Some(bytes) = read_small_asset(&path) {
                if seen_paths.insert(virtual_path.clone()) {
                    out.extend(parse_vanilla_item_definition(&virtual_path, &bytes));
                }
            }
        }
    }
}

fn scan_pack_assets(assets: &Path, out: &mut Vec<Rename>, seen_paths: &mut HashSet<String>, cem_variants: &mut HashMap<String, String>) {
    let Ok(namespaces) = std::fs::read_dir(assets) else {
        return;
    };
    for ns in namespaces.flatten() {
        let root = ns.path();
        let namespace = ns.file_name().to_string_lossy().to_string();
        for rel in ["optifine/cit", "mcpatcher/cit", "citresewn/cit"] {
            walk_dir(
                &root.join(rel),
                &format!("assets/{namespace}/{rel}"),
                out,
                seen_paths,
            );
        }
        // Modern vanilla item-model definitions live in assets/<namespace>/items.
        scan_vanilla_item_dir(
            &root.join("items"),
            &format!("assets/{namespace}/items"),
            out,
            seen_paths,
        );
        // Resolve CEM model texture-to-entity links first. The generic
        // directory pass below is a fallback for packs without .jem/.jpm data.
        scan_cem_models(&root, out, seen_paths, cem_variants);
        scan_cem_dir(
            &root.join("optifine/random/entity"),
            &format!("assets/{namespace}/optifine/random/entity"),
            out,
            seen_paths,
        );
        scan_cem_dir(
            &root.join("optifine/mob"),
            &format!("assets/{namespace}/optifine/mob"),
            out,
            seen_paths,
        );
        // ETF mirrors OptiFine's random-entity property syntax but also
        // supports its own etf/random/entity directory.
        scan_cem_dir(
            &root.join("etf/random/entity"),
            &format!("assets/{namespace}/etf/random/entity"),
            out,
            seen_paths,
        );
        // ETF can also place its random-entity properties beside vanilla
        // entity textures, rather than in an OptiFine/ETF-specific folder.
        scan_cem_dir(
            &root.join("textures/entity"),
            &format!("assets/{namespace}/textures/entity"),
            out,
            seen_paths,
        );
    }
}

fn walk_dir(
    dir: &Path,
    virtual_dir: &str,
    out: &mut Vec<Rename>,
    seen_paths: &mut HashSet<String>,
) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        let virtual_path = format!("{virtual_dir}/{name}");
        if path.is_dir() {
            walk_dir(&path, &virtual_path, out, seen_paths);
        } else if path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("properties"))
            && is_cit_properties_path(&virtual_path)
        {
            if let Some(bytes) = read_small_asset(&path) {
                if seen_paths.insert(virtual_path) {
                    let text = decode_properties_bytes(&bytes);
                    out.extend(parse_properties(&text));
                }
            }
        }
    }
}

fn scan_zip_pack(path: &Path, out: &mut Vec<Rename>, seen_paths: &mut HashSet<String>, cem_variants: &mut HashMap<String, String>) {
    let Ok(file) = std::fs::File::open(path) else {
        return;
    };
    let Ok(mut archive) = zip::ZipArchive::new(file) else {
        return;
    };

    let mut cem_model_files: HashMap<String, Vec<u8>> = HashMap::new();
    let mut cem_property_files: HashMap<String, Vec<u8>> = HashMap::new();
    let mut cem_config_files: HashMap<String, Vec<u8>> = HashMap::new();
    let mut cem_archive_bytes = 0usize;
    const MAX_CEM_ARCHIVE_BYTES: usize = 16 * 1024 * 1024;

    // Defensive bounds for malformed or unexpectedly large user-supplied packs.
    let entry_count = archive.len().min(50_000);
    for index in 0..entry_count {
        let Ok(mut entry) = archive.by_index(index) else {
            continue;
        };
        let Ok(entry_path) = entry.name() else { continue; };
        let entry_path = entry_path.into_owned();
        let is_cit = is_cit_properties_path(&entry_path);
        let is_vanilla_item = is_vanilla_item_definition_path(&entry_path);
        let is_cem_property = is_cem_properties_path(&entry_path);
        let is_cem_model = entry_path.contains("/optifine/cem/")
            && (entry_path.ends_with(".jem") || entry_path.ends_with(".jpm"));
        let is_cem_config = entry_path.contains("/optifine/cem/")
            && entry_path.ends_with(".properties");
        if !is_cit && !is_vanilla_item && !is_cem_property && !is_cem_model && !is_cem_config {
            continue;
        }

        // Property/model files are small. Refuse oversized entries rather than
        // allocating arbitrary amounts of memory from a crafted ZIP archive.
        if entry.size() > 1024 * 1024 {
            continue;
        }
        let mut bytes = Vec::new();
        if entry.take(1024 * 1024 + 1).read_to_end(&mut bytes).is_err()
            || bytes.len() > 1024 * 1024
        {
            continue;
        }

        if is_cit {
            if seen_paths.insert(entry_path) {
                out.extend(parse_properties(&decode_properties_bytes(&bytes)));
            }
        } else if is_vanilla_item {
            if seen_paths.insert(entry_path.clone()) {
                out.extend(parse_vanilla_item_definition(&entry_path, &bytes));
            }
        } else {
            if cem_archive_bytes.saturating_add(bytes.len()) > MAX_CEM_ARCHIVE_BYTES {
                continue;
            }
            cem_archive_bytes += bytes.len();
            if is_cem_model {
                if seen_paths.insert(entry_path.clone()) {
                    cem_model_files.insert(entry_path, bytes);
                }
            } else if is_cem_config {
                if seen_paths.insert(entry_path.clone()) {
                    cem_config_files.insert(entry_path, bytes);
                }
            } else {
                cem_property_files.insert(entry_path, bytes);
            }
        }
    }

    // Resolve model variants declared by optifine/cem/*.properties.
    for (config_path, bytes) in &cem_config_files {
        let Some(marker) = config_path.find("/optifine/cem/") else { continue };
        let cem_root = &config_path[..marker + "/optifine/cem".len()];
        let relative = &config_path[marker + "/optifine/cem/".len()..];
        let Some(model_base) = relative.strip_suffix(".properties") else { continue };
        let properties = decode_properties_bytes(bytes);
        for (variant, entity) in cem_model_variants(&properties, model_base) {
            cem_variants.entry(format!("{cem_root}/{variant}")).or_insert(entity);
        }
    }

    // Resolve each JEM's JPM texture references against properties in this
    // same archive before using the path-based fallback below.
    let mut pack_cem_paths = HashSet::new();
    for (model_path, bytes) in cem_model_files.iter().filter(|(path, _)| path.ends_with(".jem")) {
        let Some(marker) = model_path.find("/optifine/cem/") else { continue };
        let cem_root = &model_path[..marker + "/optifine/cem".len()];
        let relative = &model_path[marker + "/optifine/cem/".len()..];
        let entity = cem_variants.get(model_path).cloned()
            .or_else(|| cem_entity_from_model_name(relative));
        let Some(entity) = entity else { continue };
        let Ok(json) = serde_json::from_slice::<serde_json::Value>(bytes) else { continue };

        let mut textures = Vec::new();
        let mut visited = HashSet::new();
        collect_cem_textures(&json, &mut textures);
        collect_cem_model_json_from_map(
            cem_root,
            &json,
            &cem_model_files,
            &mut visited,
            &mut textures,
        );

        let namespace_root = &model_path[..marker];
        for texture in textures {
            let mut file_names = vec![format!("{texture}.properties")];
            if let Some(last) = texture.rsplit('/').next() {
                let fallback = format!("{last}.properties");
                if !file_names.contains(&fallback) {
                    file_names.push(fallback);
                }
            }
            for base in ["optifine/random/entity", "optifine/mob"] {
                for file_name in &file_names {
                    let property_path = format!("{namespace_root}/{base}/{file_name}");
                    let Some(property_bytes) = cem_property_files.get(&property_path) else {
                        continue;
                    };
                    if seen_paths.contains(&property_path) && !pack_cem_paths.contains(&property_path) {
                        continue;
                    }
                    seen_paths.insert(property_path.clone());
                    pack_cem_paths.insert(property_path);
                    out.extend(parse_cem_properties(&decode_properties_bytes(property_bytes), &entity));
                }
            }
        }
    }

    // Fallback for CEM packs that provide name properties but no usable JEM/JPM
    // link (or use a non-standard model naming convention).
    for (property_path, bytes) in cem_property_files {
        if seen_paths.insert(property_path.clone()) {
            if let Some(entity) = cem_entity_from_path(&property_path) {
                out.extend(parse_cem_properties(&decode_properties_bytes(&bytes), &entity));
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
        scan_active_packs(game_dir, &mut out);
    }
    let fallback = config_dir.join("rp_renames").join("renames.txt");
    if let Ok(text) = std::fs::read_to_string(&fallback) {
        out.extend(parse_renames_txt(&text));
    }
    out.sort_by(|a, b| {
        a.name.to_lowercase().cmp(&b.name.to_lowercase())
            .then_with(|| a.item.cmp(&b.item))
            .then_with(|| a.name_pattern.cmp(&b.name_pattern))
            .then_with(|| a.stack_size.cmp(&b.stack_size))
            .then_with(|| a.damage.cmp(&b.damage))
            .then_with(|| a.enchantment_ids.cmp(&b.enchantment_ids))
            .then_with(|| a.enchantment_levels.cmp(&b.enchantment_levels))
            .then_with(|| a.description.cmp(&b.description))
            .then_with(|| a.entity.cmp(&b.entity))
    });
    out.dedup_by(|a, b| a.same_definition(b));
    *store().lock().unwrap() = out;
}

// --- panel geometry ------------------------------------------------------------

pub const PANEL_W: f32 = 144.0;
pub const LIST_TOP_OFFSET: f32 = 40.0;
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
    fn decodes_java_properties_bytes_as_iso_8859_1() {
        assert_eq!(decode_properties_bytes(&[b'c', b'a', b'f', 0xe9]), "café");
    }

    #[test]
    fn parses_enabled_resource_packs_in_lowest_priority_first_order() {
        let options = "lang:en_us\nresourcePacks:[\"vanilla\",\"file/low.zip\",\"file/high\"]\n";
        let ids = parse_active_resource_pack_ids(options).expect("resource pack list");
        assert_eq!(ids, vec![String::from("vanilla"), String::from("file/low.zip"), String::from("file/high")]);
    }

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
            "items=minecraft:diamond_sword,\\\n  minecraft:stick\nnbt.display.Name=ipattern:Ruby\\ Blade\n",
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
    fn retains_cit_stack_predicates_and_description() {
        let parsed = parse_properties(
            "items=minecraft:diamond_sword\nstackSize=2-4\ndamage=10-50\nenchantmentIDs=minecraft:sharpness\nenchantmentLevels=2-5\n$rpr.description=Forged for heroes\nnbt.display.Name=ipattern:Ruby*\n",
        )
        .into_iter()
        .next()
        .expect("CIT metadata");
        assert_eq!(parsed.name, "Ruby");
        assert_eq!(parsed.name_pattern.as_deref(), Some("ipattern:Ruby*"));
        assert_eq!(parsed.stack_size.as_deref(), Some("2-4"));
        assert_eq!(parsed.damage.as_deref(), Some("10-50"));
        assert_eq!(parsed.enchantment_ids.as_deref(), Some("minecraft:sharpness"));
        assert_eq!(parsed.enchantment_levels.as_deref(), Some("2-5"));
        assert_eq!(parsed.description.as_deref(), Some("Forged for heroes"));
    }

    #[test]
    fn maps_optifine_cem_model_filenames_to_entity_ids() {
        assert_eq!(cem_entity_from_model_name("horse/horse_skeleton.jem").as_deref(), Some("minecraft:skeleton_horse"));
        assert_eq!(cem_entity_from_model_name("bear.jem").as_deref(), Some("minecraft:polar_bear"));
        assert_eq!(cem_entity_from_model_name("zombie_villager.jem").as_deref(), Some("minecraft:zombie_villager"));
    }

    #[test]
    fn maps_cem_models_property_variants_to_the_base_entity() {
        let variants = cem_model_variants(
            "models.1=1\nmodels.2=2\nmodels.3=3\n",
            "cow",
        );
        assert_eq!(variants.get("cow.jem").map(String::as_str), Some("minecraft:cow"));
        assert_eq!(variants.get("cow2.jem").map(String::as_str), Some("minecraft:cow"));
        assert_eq!(variants.get("cow3.jem").map(String::as_str), Some("minecraft:cow"));
    }

    #[test]
    fn extracts_nested_cem_model_textures() {
        let json: serde_json::Value = serde_json::from_str(
            r#"{"models":[{"model":"parts/head.jpm"}],"texture":"textures/entity/test/main.png"}"#
        ).expect("valid CEM model JSON");
        let files = HashMap::from([
            (
                "assets/minecraft/optifine/cem/parts/head.jpm".to_string(),
                br#"{"texture":"textures/entity/test/head.png"}"#.to_vec(),
            ),
            (
                "assets/minecraft/optifine/cem/parts/helmet.jpm".to_string(),
                br#"{"texture":"textures/entity/test/helmet.png"}"#.to_vec(),
            ),
        ]);

        let mut textures = Vec::new();
        let mut visited = HashSet::new();
        collect_cem_textures(&json, &mut textures);
        collect_cem_model_json_from_map(
            "assets/minecraft/optifine/cem",
            &json,
            &files,
            &mut visited,
            &mut textures,
        );
        assert_eq!(textures, vec!["test/main", "test/head"]);

        // ZIP-pack model references may include the CEM root or ./ prefix.
        let prefixed: serde_json::Value = serde_json::from_str(
            r#"{"models":[{"model":"optifine/cem/parts/head.jpm"}]}"#
        ).expect("valid prefixed CEM model JSON");
        let mut prefixed_visited = HashSet::new();
        collect_cem_model_json_from_map(
            "assets/minecraft/optifine/cem",
            &prefixed,
            &files,
            &mut prefixed_visited,
            &mut textures,
        );
        let dotted: serde_json::Value = serde_json::from_str(
            r#"{"models":[{"model":"./parts/helmet.jpm"}]}"#
        ).expect("valid relative CEM model JSON");
        let mut dotted_visited = HashSet::new();
        collect_cem_model_json_from_map(
            "assets/minecraft/optifine/cem",
            &dotted,
            &files,
            &mut dotted_visited,
            &mut textures,
        );
        assert_eq!(textures, vec!["test/main", "test/head", "test/helmet"]);

        let mut missing_visited = HashSet::new();
        collect_cem_model_json(
            Path::new("/definitely-not-present"),
            &json,
            &mut missing_visited,
            &mut Vec::new(),
        );
        assert!(missing_visited.is_empty());
    }

    #[test]
    fn matches_cit_item_tags_from_horizon_item_registry() {
        let rename = Rename {
            item: "#minecraft:axes".into(),
            name: "Chopper".into(),
            name_pattern: None,
            stack_size: None,
            damage: None,
            enchantment_ids: None,
            enchantment_levels: None,
            description: None,
            entity: None,
            preview_item: None,
        };
        let stack = horizon_client::items::ItemStack::new("minecraft:diamond_axe", 1);
        let tags = std::collections::HashMap::from([(
            "minecraft:axes".to_string(),
            std::collections::HashSet::from(["minecraft:diamond_axe".to_string()]),
        )]);
        assert!(rename.matches_stack(&stack, 0, &tags));
    }

    #[test]
    fn previews_percent_damage_ranges_using_item_durability() {
        assert_eq!(preview_damage_value("10-50%", 250), Some(25));
        assert_eq!(preview_damage_value("10%-50%", 250), Some(25));
        assert_eq!(preview_damage_value("10%", 250), Some(25));
    }

    #[test]
    fn matches_percent_damage_ranges_against_item_max_damage() {
        let rename = Rename {
            item: "minecraft:diamond_sword".into(),
            name: "Worn".into(),
            name_pattern: None,
            stack_size: None,
            damage: Some("10%-50%".into()),
            enchantment_ids: None,
            enchantment_levels: None,
            description: None,
            entity: None,
            preview_item: Some("minecraft:diamond_sword".into()),
        };
        let mut stack = horizon_client::items::ItemStack::new("minecraft:diamond_sword", 1);
        stack.damage = 25;
        assert!(rename.matches_stack(&stack, 100, &std::collections::HashMap::new()));
        stack.damage = 55;
        assert!(!rename.matches_stack(&stack, 100, &std::collections::HashMap::new()));
    }

    #[test]
    fn matches_cit_enchantment_ids_and_levels() {
        let rename = Rename {
            item: "minecraft:diamond_sword".into(),
            name: "Sharp".into(),
            name_pattern: None,
            stack_size: None,
            damage: None,
            enchantment_ids: Some("minecraft:sharpness smite".into()),
            enchantment_levels: Some("3-5".into()),
            description: None,
            entity: None,
            preview_item: Some("minecraft:diamond_sword".into()),
        };
        let mut stack = horizon_client::items::ItemStack::new("minecraft:diamond_sword", 1);
        stack.data_mut().enchantments.push((std::sync::Arc::from("minecraft:sharpness"), 4));
        assert!(rename.matches_stack(&stack, 0, &std::collections::HashMap::new()));
        stack.extra.as_mut().unwrap().enchantments[0].1 = 2;
        assert!(!rename.matches_stack(&stack, 0, &std::collections::HashMap::new()));
    }

    #[test]
    fn derives_readable_examples_from_common_regex_patterns() {
        assert_eq!(display_name_from_pattern("regex:.*(Ruby|Sapphire).*"), "Ruby");
        assert_eq!(display_name_from_pattern("iregex:^Sword[0-9]+$"), "Sword0");
    }

    #[test]
    fn normalizes_item_tag_targets() {
        let parsed = parse_properties(
            "items=#axes\nnbt.display.Name=ipattern:Chopper\n",
        );
        assert_eq!(parsed[0].item, "#minecraft:axes");
    }

    #[test]
    fn discovers_custom_names_in_vanilla_item_model_conditions() {
        let json = br#"{
            "model": {
                "type": "minecraft:condition",
                "property": "minecraft:component",
                "predicate": "minecraft:custom_name",
                "value": {"text": "Claymore"},
                "on_true": {"type": "minecraft:model", "model": "minecraft:item/claymore"}
            }
        }"#;
        let parsed = parse_vanilla_item_definition(
            "assets/minecraft/items/iron_sword.json",
            json,
        );
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].item, "minecraft:iron_sword");
        assert_eq!(parsed[0].name, "Claymore");
        assert_eq!(parsed[0].name_pattern.as_deref(), Some("vanilla-component:minecraft:custom_name:Claymore"));
    }

    #[test]
    fn discovers_custom_names_in_vanilla_component_select_cases() {
        let json = br#"{
            "model": {
                "type": "minecraft:select",
                "property": "minecraft:component",
                "component": "minecraft:custom_name",
                "cases": [
                    {"when": "Broadsword", "model": {"type": "minecraft:model", "model": "minecraft:item/a"}},
                    {"when": ["Saber", "Cutlass"], "model": {"type": "minecraft:model", "model": "minecraft:item/b"}}
                ],
                "fallback": {"type": "minecraft:model", "model": "minecraft:item/base"}
            }
        }"#;
        let parsed = parse_vanilla_item_definition(
            "assets/ksepsp/items/iron_sword.json",
            json,
        );
        let names: Vec<&str> = parsed.iter().map(|rename| rename.name.as_str()).collect();
        assert_eq!(names, vec!["Broadsword", "Saber", "Cutlass"]);
        assert!(parsed.iter().all(|rename| rename.item == "ksepsp:iron_sword"));
    }

    #[test]
    fn ignores_non_custom_name_item_model_conditions() {
        let json = br#"{
            "model": {
                "type": "minecraft:condition",
                "property": "minecraft:component",
                "predicate": "minecraft:custom_data",
                "value": {"foo": "bar"}
            }
        }"#;
        assert!(parse_vanilla_item_definition(
            "assets/minecraft/items/stick.json",
            json,
        ).is_empty());
    }

    #[test]
    fn maps_nested_vanilla_item_definition_paths_to_item_ids() {
        assert_eq!(
            item_id_from_definition_path("assets/example/items/weapons/long_sword.json").as_deref(),
            Some("example:weapons/long_sword")
        );
        assert!(item_id_from_definition_path("assets/example/models/item/long_sword.json").is_none());
        assert!(item_id_from_definition_path("pack.mcmeta").is_none());
    }

    #[test]
    fn parses_cem_names_and_entity_from_properties() {
        let parsed = parse_cem_properties(
            "skins.1=1\nname.1=pattern:Angry*\nskins.2=2\nname.2=iregex:.*Blue\n",
            "minecraft:cow",
        );
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].item, "minecraft:name_tag");
        assert_eq!(parsed[0].name, "Angry");
        assert_eq!(parsed[0].entity.as_deref(), Some("minecraft:cow"));
        assert_eq!(parsed[0].preview_item.as_deref(), Some("minecraft:cow_spawn_egg"));
        assert_eq!(parsed[1].name, "Blue");
    }

    #[test]
    fn parses_etf_textures_and_multiple_quoted_entity_names() {
        let parsed = parse_cem_properties(
            r#"textures.1=2
names.1="RoBro 3000" "Enclave Eyebot"
"#,
            "minecraft:allay",
        );
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].name, "RoBro 3000");
        assert_eq!(parsed[1].name, "Enclave Eyebot");
        assert!(is_cem_properties_path("assets/minecraft/etf/random/entity/allay/allay.properties"));
        assert!(is_cem_properties_path("assets/minecraft/textures/entity/allay.properties"));
    }

    #[test]
    fn recognizes_cem_property_locations_and_model_aliases() {
        assert!(is_cem_properties_path("assets/minecraft/optifine/random/entity/cow/cow.properties"));
        assert!(is_cem_properties_path("assets/minecraft/optifine/mob/zombie.properties"));
        assert_eq!(
            cem_entity_from_path("assets/minecraft/optifine/random/entity/bear/bear.properties").as_deref(),
            Some("minecraft:polar_bear")
        );
        assert_eq!(
            cem_entity_from_path("assets/minecraft/optifine/random/entity/horse/horse_skeleton.properties").as_deref(),
            Some("minecraft:skeleton_horse")
        );
        assert_eq!(
            cem_entity_from_path("assets/minecraft/optifine/random/entity/horse/horse_zombie.properties").as_deref(),
            Some("minecraft:zombie_horse")
        );
        assert!(!is_cem_properties_path("assets/minecraft/optifine/cem/cow.jem"));
    }

    #[test]
    fn matches_stack_size_and_damage_ranges() {
        let rename = Rename {
            item: "minecraft:diamond_sword".into(),
            name: "Ruby".into(),
            name_pattern: None,
            stack_size: Some("2-4".into()),
            damage: Some("10-50".into()),
            enchantment_ids: None,
            enchantment_levels: None,
            description: None,
            entity: None,
            preview_item: Some("minecraft:diamond_sword".into()),
        };
        let mut stack = horizon_client::items::ItemStack::new("minecraft:diamond_sword", 3);
        stack.damage = 25;
        assert!(rename.matches_stack(&stack, 100, &std::collections::HashMap::new()));
        stack.count = 1;
        assert!(!rename.matches_stack(&stack, 100, &std::collections::HashMap::new()));
        stack.count = 3;
        stack.damage = 60;
        assert!(!rename.matches_stack(&stack, 100, &std::collections::HashMap::new()));
        stack.item = std::sync::Arc::from("minecraft:stick");
        stack.damage = 25;
        assert!(!rename.matches_stack(&stack, 100, &std::collections::HashMap::new()));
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


/// Render the selected CEM target with Horizon's own mob/CEM renderer.
/// The CEM model and texture overrides are loaded from the active resource
/// packs by Horizon, so this uses the same rendering path as in-world mobs.
pub fn draw_cem_mob_preview(
    game: &crate::game::Game<'_>,
    batch: &mut horizon_client::mod_api::HudBatch,
    entity: &str,
    custom_name: &str,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
) {
    use horizon_core::geometry::Vec3;
    use horizon_client::mobs::{Mob, cem_anim, render};
    let Some(kind) = game.res.mob_types().get(entity).cloned() else {
        game.native_text(
            batch,
            entity.rsplit(':').next().unwrap_or(entity),
            [x0 + 2.0, y0 + 12.0],
            0xFF_FF_FF_FF,
            false,
        );
        return;
    };

    let mut mob = Mob::new(0, kind, Vec3::ZERO, 0.0);
    // ETF/EMF select random textures and CEM models using the entity's name.
    mob.custom_name = Some(custom_name.to_string());

    // A standalone preview mob has no world tick to choose ETF random
    // textures. Seed the same selection pipeline with neutral surroundings;
    // name-based rules (the important part for rename previews) still apply.
    {
        let data = game.res.mob_data();
        let textures = data.random_textures.read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let seen = horizon_client::mobs::random_textures::Seen {
            biome: None,
            y: 64,
            blocks: Vec::new(),
            moon_phase: 0,
            day_time: 0,
            weather: horizon_optifine::random::Weather::Clear,
        };
        horizon_client::mobs::random_textures::choose(
            &mut mob,
            &textures,
            data,
            Some(seen),
            0,
        );
    }

    mob.body_yaw = 180.0;
    mob.previous_body_yaw = mob.body_yaw;
    mob.head_yaw = mob.body_yaw;
    mob.previous_head_yaw = mob.head_yaw;
    mob.hurt_time = 0;
    mob.death_time = 0;

    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let x_angle = ((cx - game.cursor.0) / 40.0).atan();
    let y_angle = ((cy - game.cursor.1) / 40.0).atan();
    mob.body_yaw = 180.0 + x_angle * 20.0;
    mob.previous_body_yaw = mob.body_yaw;
    mob.head_yaw = mob.body_yaw + x_angle * 20.0;
    mob.previous_head_yaw = mob.head_yaw;
    mob.head_pitch = -y_angle * 20.0;
    mob.previous_head_pitch = mob.head_pitch;

    let camera = glam::DVec3::ZERO;
    let atlas = &game.gui.atlas;
    let lookup = |name: &str| atlas.sprites.get(name).map(|r| [r.u0, r.v0, r.u1, r.v1]);
    let mut verts = Vec::new();
    cem_anim::in_gui(|| {
        render::render_with(
            &mob,
            1.0,
            camera,
            &lookup,
            240 | 240 << 8,
            game.res.mob_data(),
            &[],
            &mut verts,
        );
    });

    let height = mob.kind.height as f32;
    let size = (y1 - y0) / height.max(1.0) * 0.82;
    let gui = glam::Mat4::from_translation(glam::Vec3::new(cx, cy, 0.0))
        * glam::Mat4::from_scale(glam::Vec3::new(size, size, -size))
        * glam::Mat4::from_translation(glam::Vec3::new(0.0, height / 2.0 + 0.15, 0.0))
        * glam::Mat4::from_rotation_z(std::f32::consts::PI)
        * glam::Mat4::from_rotation_x((y_angle * 20.0).to_radians());
    let mut quads: Vec<(f32, [[f32; 2]; 4], [[f32; 2]; 4], u32)> = Vec::new();
    for q in verts.as_chunks::<4>().0 {
        let p: [glam::Vec3; 4] =
            std::array::from_fn(|i| gui.transform_point3(glam::Vec3::from_array(q[i].pos)));
        let n = (p[1] - p[0]).cross(p[2] - p[0]);
        if n.z >= 0.0 {
            continue;
        }
        let n = n.normalize_or_zero();
        let shade = (0.55 + 0.45 * -n.z - 0.15 * n.y).clamp(0.4, 1.0);
        let c = q[0].color;
        let ch = |shift: u32| ((((c >> shift) & 255) as f32 * shade) as u32) << shift;
        let color = (c & 0xFF00_0000) | ch(0) | ch(8) | ch(16);
        let depth = p.iter().map(|v| v.z).sum::<f32>() / 4.0;
        quads.push((
            depth,
            p.map(|v| [v.x, v.y]),
            std::array::from_fn(|i| q[i].uv),
            color,
        ));
    }
    quads.sort_by(|a, b| a.0.total_cmp(&b.0));
    let start = batch.vertices.len();
    for (_, p, uv, color) in quads {
        batch.quad(p, uv, color);
    }
    batch.clip_since(start, x0, y0, x1, y1);
}
