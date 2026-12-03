// Clicking a rename replaces the focused anvil name field through Horizon's
// own station editor, preserving the normal menu update/network path.
fn rp_renames_screen_click(
    game: &mut crate::game::Game<'_>,
    block: &str,
    data: &[i32],
    at: [f32; 2],
    right: bool,
) {
    use std::sync::atomic::Ordering;
    use crate::game::rp_renames as m;
    let _ = (block, data);
    if !m::ANVIL_OPEN.load(Ordering::Relaxed) {
        return;
    }
    let Some(panel) = *m::panel().lock().unwrap() else {
        return;
    };
    if !m::inside(panel, at) {
        return;
    }
    let renames = m::current_renames(game);
    if renames.is_empty() {
        return;
    }
    let list_top = panel[1] + m::LIST_TOP_OFFSET;
    let visible = ((panel[3] - m::LIST_TOP_OFFSET - 10.0) / m::LINE_H).max(1.0) as usize;
    let list_bottom = list_top + visible as f32 * m::LINE_H;
    if at[1] < list_top || at[1] >= list_bottom {
        return;
    }
    let max_scroll = renames.len().saturating_sub(visible);
    let scroll = (*m::scroll().lock().unwrap()).min(max_scroll);
    let row = ((at[1] - list_top) / m::LINE_H) as usize;
    let idx = scroll + row;
    if idx >= renames.len() {
        return;
    }
    if right || !game.station_typing() {
        return;
    }
    *m::selected().lock().unwrap() = Some(idx);
    let r = &renames[idx];

    // Horizon's station editor exposes the same select-all + text insertion
    // operations used by its native Ctrl+A and typing handlers. This updates
    // the anvil result and sends the normal rename packet; no chat workaround.
    game.station_shortcut(horizon_client::clipboard::EditShortcut::SelectAll);
    game.station_text(Some(&r.name), false);
}