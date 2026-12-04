//! Native entry point for RP Renames. The game-specific code is injected into
//! Horizon's game module by the native support-module declaration.
use mod_api::{self, Hooks};

#[derive(Default)]
struct RpRenames;

#[mod_api::horizon_mod]
impl Hooks for RpRenames {}
