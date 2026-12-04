// Apply a clicked CIT preset through Horizon's mutable workstation input path.
fn rp_renames_client_tick_pre(game: &mut Game<'_>) {
    if !crate::game::rp_renames::ANVIL_OPEN.load(std::sync::atomic::std::sync::atomic::Ordering::Relaxed)
        || !crate::game::rp_renames::APPLY_PENDING.swap(false, std::sync::atomic::Ordering::Relaxed)
    {
        return;
    }

    let Some(index) = *crate::game::rp_renames::selected().lock().unwrap() else {
        return;
    };
    let Some(rename) = crate::game::rp_renames::store().lock().unwrap().get(index).cloned() else {
        return;
    };
    // Entity/CEM entries are previews, not item rename presets.
    if rename.entity.is_some() {
        return;
    }

    // Horizon's anvil edit box has a 50-character limit. Use its own text
    // path so the result slot and remote rename packet are refreshed normally.
    let name: String = rename.name.chars().take(50).collect();
    for _ in 0..50 {
        game.station_text(None, true);
    }
    if !name.is_empty() {
        game.station_text(Some(&name), false);
    }
}
