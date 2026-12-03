# RP Renames — Horizon port

A native Horizon port of the RP Renames resource-pack browser.

## Current implementation

- Detects CIT `.properties` files in unpacked resource packs.
- Detects CIT files inside `.zip` resource packs without extracting the archive.
- Recognizes OptiFine, MCPatcher and CIT Resewn CIT directory layouts.
- Reads `items` / `matchItems` and `nbt.display.Name` properties.
- Draws the resolved Minecraft item model icon beside each rename in the anvil list.
- Includes regression tests for the property parser and ZIP entry path filter.
- Clears the overlay state when a non-anvil screen is opened.

## Not implemented yet

- Full CIT predicate handling (damage, enchantments, NBT, stack size, item lists and glob patterns).
- Mapping CIT identifiers to actual game item objects.
- A dedicated enlarged/rotating 3D item preview (the list currently draws standard 2D GUI item icons).
- CEM parsing and entity previews.
- Writing the selected rename into the anvil name field.
- Resource-pack priority and active-pack filtering.

## Build and validation

This repository contains Horizon mixin sources, not a standalone Cargo crate. The ZIP reader uses the `zip` crate already present in the inspected Horizon client source tree; the pinned target revision still needs a native build check. The tests are added but have not yet been executed against the target Horizon SDK.

See the open implementation PR for the current incremental changes:
https://github.com/Misha1123213/Misha1123213-RP-Renames-HorizonPort/pull/1
