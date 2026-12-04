# RP Renames — Horizon port

A native Horizon port of the RP Renames resource-pack browser.

## Current implementation

- Scans only enabled resource packs from `options.txt`, highest priority first; the top-priority file wins when packs contain the same asset path.
- Scans unpacked and ZIP resource packs without extracting archives.
- Recognizes OptiFine, MCPatcher and CIT Resewn CIT directory layouts, plus modern vanilla item definitions under `assets/<namespace>/items/*.json`.
- Parses `items` / `matchItems`, including multiple targets, Java `.properties` ISO-8859-1 decoding, escaping/continuations, and component or legacy custom-name properties.
- Retains CIT custom-name patterns, stack-size ranges, damage ranges, enchantment IDs/levels and description metadata.
- Extracts editable `minecraft:custom_name` choices from vanilla item-model `minecraft:condition` component predicates and `minecraft:select` component cases; preview stacks receive that custom-name component so Horizon can resolve the selected custom item model.
- Filters the anvil list against the actual first input stack reported by Horizon, including item-tag expansion, stack-size ranges, absolute/percentage damage ranges, and enchantment ID/level predicates.
- Draws resolved item icons and representative CIT preview stacks (count, damage and enchantments), plus a 32px enlarged selected-entry preview. Selected CEM/ETF entries create the selected mob, apply the chosen custom name, run Horizon's ETF random-texture chooser with neutral surroundings, and render through Horizon's CEM-aware mob renderer; this path compiles against the pinned SDK but still needs in-game validation.
- Scans OptiFine `random/entity`, `mob`, ETF `etf/random/entity`, and vanilla `textures/entity` property paths for `name.N` / `names.N` plus `skins.N` / `textures.N` entity rename rules; for unpacked and ZIP packs, follows `.jem` model JSON and nested `.jpm` references to associate texture property files with model entity IDs.
- Clicking a row selects all text in Horizon's native anvil rename editor and inserts the chosen name through its normal station update path.
- Clears overlay state when a non-anvil screen opens.
- Includes 29 parser, Java-properties encoding, CEM/ETF, vanilla item-model, active-pack-order, range, item-tag and enchantment regression tests; all 29 pass in CI against the pinned SDK.

## Remaining work

- Remaining CIT matching: arbitrary NBT/components and exact regex matching.
- Expand the partial `.jem` / `.jpm` model-to-entity mapping to the full vanilla CEM model registry and validate the selected-mob CEM preview in-game.
- Expand vanilla item-model parsing to all component predicates and richer text-component serialization. Current support extracts `minecraft:custom_name` condition/select cases; other component properties are not yet catalogued.
- Validate ETF/EMF entity rename discovery against actual `.properties` / model files. KSEPSP documents Allay renames and Skeleton Horse / Minecart vehicle names that require ETF and EMF; ETF's documented `names.N`, `textures.N`, and `etf/random/entity` conventions are now supported, but the pack archive itself has not yet been parsed.
- A true rotating 3D item viewport; the selected-item detail preview currently scales Horizon's standard GUI item render.
- Favorites, search tabs, pagination and the full original RPRenames interaction layout.

## Build and validation

This repository contains Horizon mixin sources, not a standalone Cargo crate. The exact pinned Horizon revision (`fdc87aecdbd116bf1e08adcd062fcbaea8c2e2ca`) is the `Rayan-XOO/horizon` Android-port fork. The injected module passed `cargo check --locked -p horizon-client --bin horizon-client --no-default-features` and all 29 targeted tests in GitHub Actions on commit `3a6d68e5e02942ab5d9a82c3e8c702f15755bcb1`. This confirms source/API compatibility with that pinned fork only. Its legacy native bundle tooling and package flow must not be confused with the current desktop Horizon native `.hmod` format. A compatible launcher-native build, correct package generation, and in-game validation are still required.

## Test resource pack

KSEPSP is used as a compatibility fixture, not as a hard-coded target. Its documentation describes the 9.5.1 pack for Minecraft 1.21.5+ as using vanilla resource-pack features for custom item textures, and says entity renames require ETF and EMF. This exposes compatibility work beyond the current OptiFine/MCPatcher/CIT Resewn and OptiFine CEM scanners: modern vanilla item-model definitions and ETF/EMF entity rename conventions must be handled generically. The pack archive itself has not yet been downloaded or parsed, so the exact JSON layouts still need inspection.

See the open implementation PR for the current incremental changes:
https://github.com/Misha1123213/Misha1123213-RP-Renames-HorizonPort/pull/1
