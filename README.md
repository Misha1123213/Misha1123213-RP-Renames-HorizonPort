# RP Renames — Horizon port

A native Horizon port of the RP Renames resource-pack browser.

## Current implementation

- Scans only enabled resource packs from `options.txt`, highest priority first; the top-priority file wins when packs contain the same asset path.
- Scans unpacked and ZIP resource packs without extracting archives.
- Recognizes OptiFine, MCPatcher and CIT Resewn CIT directory layouts.
- Parses `items` / `matchItems`, including multiple targets, Java `.properties` ISO-8859-1 decoding, escaping/continuations, and component or legacy custom-name properties.
- Retains CIT custom-name patterns, stack-size ranges, damage ranges, enchantment IDs/levels and description metadata.
- Filters the anvil list against the actual first input stack reported by Horizon, including item-tag expansion, stack-size ranges, absolute/percentage damage ranges, and enchantment ID/level predicates.
- Draws resolved item icons and representative CIT preview stacks (count, damage and enchantments), plus a 32px enlarged selected-entry preview. Selecting a CEM entry also shows Horizon's depth-buffered, cursor-rotated 3D player/equipment preview (the local player's current appearance, not the selected mob's CEM model).
- Scans OptiFine `random/entity` and `mob` property paths for `name.N` / `skins.N` CEM rename entries; for unpacked and ZIP packs, follows `.jem` model JSON and nested `.jpm` references (including `optifine/cem/`-rooted and `./`-relative paths) to associate texture property files with model entity IDs.
- Clicking a row selects all text in Horizon's native anvil rename editor and inserts the chosen name through its normal station update path.
- Clears overlay state when a non-anvil screen opens.
- Includes parser, Java-properties encoding, CEM, active-pack-order, range and enchantment regression tests (not yet executed in the target SDK).

## Remaining work

- Remaining CIT matching: arbitrary NBT/components and exact regex matching.
- Expand the partial `.jem` / `.jpm` model-to-entity mapping to the full vanilla CEM model registry and render the selected mob's actual CEM model. The current 3D preview shows the local player and currently equipped gear, not the selected CEM target.
- A true rotating 3D item viewport; the selected-item detail preview currently scales Horizon's standard GUI item render.
- Favorites, search tabs, pagination and the full original RPRenames interaction layout.

## Build and validation

This repository contains Horizon mixin sources, not a standalone Cargo crate. The exact pinned Horizon revision (`fdc87aecdbd116bf1e08adcd062fcbaea8c2e2ca`) contains the `zip` 9.1.3 and `serde_json` 1.0.151 dependencies, the item-model drawing API, and the station editor methods used by this port. A native build against the launcher SDK is still required. The tests are added but have not yet been executed against the target Horizon SDK.

See the open implementation PR for the current incremental changes:
https://github.com/Misha1123213/Misha1123213-RP-Renames-HorizonPort/pull/1
