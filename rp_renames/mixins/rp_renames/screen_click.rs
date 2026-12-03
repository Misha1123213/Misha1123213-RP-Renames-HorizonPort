// Capture physical mouse clicks before the vanilla anvil screen receives them.
// The panel consumes both press and release so it cannot activate slots below it.
fn rp_renames_mouse_button_pre(
    game: &mut crate::game::Game<'_>,
    button: i32,
    pressed: bool,
    modifiers: u32,
    canceled: &mut bool,
) {
    use std::sync::atomic::Ordering;
    use crate::game::rp_renames as m;
    let _ = modifiers;

    if !pressed {
        if m::PANEL_MOUSE_DOWN.swap(false, Ordering::Relaxed) {
            *canceled = true;
        }
        return;
    }
    if !m::ANVIL_OPEN.load(Ordering::Relaxed) {
        return;
    }
    let Some(panel) = *m::panel().lock().unwrap() else {
        return;
    };
    let at = [game.cursor.0 as f32, game.cursor.1 as f32];
    if !m::inside(panel, at) {
        return;
    }

    m::PANEL_MOUSE_DOWN.store(true, Ordering::Relaxed);
    *canceled = true;
    if button != 0 {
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

    *m::selected().lock().unwrap() = Some(idx);
    let name = renames[idx].name.clone();

    // Select all and type through Horizon's station editor. This triggers the
    // normal anvil result update rather than sending a chat message.
    game.station_shortcut(horizon_client::clipboard::EditShortcut::SelectAll);
    game.station_text(Some(&name), false);
}
