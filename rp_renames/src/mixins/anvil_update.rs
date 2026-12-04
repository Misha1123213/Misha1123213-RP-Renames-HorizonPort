// Injects the player-selected rename into the anvil's rename box.
// When the player clicks a rename row in the panel, the name is stored as
// a pending rename. On the next anvil update we copy it into the rename
// field so the anvil shows the custom name and updates its result.
use mod_api::item::menu::AnvilUpdate;

fn rp_renames_anvil_update(
    _player: u128,
    _player_entity_id: i32,
    _pos: [i32; 3],
    update: &mut AnvilUpdate,
    _cancel: &mut bool,
) {
    let pending = crate::game::rp_renames::pending_rename().lock().unwrap().take();
    if let Some(name) = pending {
        if !name.is_empty() {
            update.name = Some(name);
        }
    }
}