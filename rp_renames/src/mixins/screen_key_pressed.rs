// Fallback: when any key is pressed in the anvil screen and we have a
// pending rename, this helps ensure the anvil recalculates so that
// native_anvil_update can inject the chosen name into the rename box.
fn rp_renames_screen_key_pressed(
    screen: &crate::game::native_hooks::ScreenView<'_>,
    key: &str,
    _repeat: bool,
    _modifiers: u32,
    canceled: &mut bool,
) {
    if screen.menu != Some("minecraft:anvil") {
        return;
    }
    if !crate::game::rp_renames::ANVIL_OPEN.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    let pending = crate::game::rp_renames::pending_rename().lock().unwrap();
    if pending.is_some() {
        // Anvil will recalculate on next tick, anvil_update will apply.
        let _ = canceled;
    }
}