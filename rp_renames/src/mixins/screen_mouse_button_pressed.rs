// Select a rename row when the player clicks inside the anvil side panel.
fn rp_renames_mouse_button_pressed(
    screen: &ScreenView<'_>,
    button: i32,
    _modifiers: u32,
) {
    if button != 0 || screen.menu != Some("minecraft:anvil")
        || !crate::game::rp_renames::ANVIL_OPEN.load(std::sync::atomic::Ordering::Relaxed)
    {
        return;
    }

    let Some(panel) = *crate::game::rp_renames::panel().lock().unwrap() else {
        return;
    };
    if !crate::game::rp_renames::inside(panel, screen.mouse) {
        return;
    }

    let list_top = panel[1] + crate::game::rp_renames::LIST_TOP_OFFSET;
    let row = ((screen.mouse[1] - list_top) / crate::game::rp_renames::LINE_H).floor();
    if row < 0.0 {
        return;
    }

    let renames = crate::game::rp_renames::store().lock().unwrap();
    let visible = ((panel[3] - crate::game::rp_renames::LIST_TOP_OFFSET - 10.0)
        / crate::game::rp_renames::LINE_H).max(1.0) as usize;
    let scroll = *crate::game::rp_renames::scroll().lock().unwrap();
    let index = scroll.saturating_add(row as usize);
    if index < renames.len() && index < scroll.saturating_add(visible) {
        *crate::game::rp_renames::selected().lock().unwrap() = Some(index);
        crate::game::rp_renames::APPLY_PENDING.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}
