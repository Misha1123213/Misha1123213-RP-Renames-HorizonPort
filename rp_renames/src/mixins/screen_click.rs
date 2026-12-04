// Mouse-click handling over the renames panel next to the anvil.
// Clicking a row selects it; the selected rename is then injected into the
// anvil's rename box through the native_anvil_update hook.
use crate::game::Game;
use crate::game::native_hooks::ScreenView;

fn rp_renames_screen_click(
    game: &Game<'_>,
    screen: &ScreenView<'_>,
    button: i32,
    modifiers: u32,
) {
    // Only handle left mouse button (button 0) over the anvil screen.
    if button != 0 {
        return;
    }
    if screen.menu != Some("minecraft:anvil") {
        return;
    }
    if !crate::game::rp_renames::ANVIL_OPEN.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }

    let Some(panel) = *crate::game::rp_renames::panel().lock().unwrap() else {
        return;
    };
    let renames = crate::game::rp_renames::current_renames(game);
    if renames.is_empty() {
        return;
    }

    let mx = screen.mouse[0];
    let my = screen.mouse[1];

    // Must be inside the panel bounds.
    if mx < panel[0] || mx > panel[0] + panel[2] || my < panel[1] || my > panel[1] + panel[3] {
        return;
    }

    let list_top = panel[1] + crate::game::rp_renames::LIST_TOP_OFFSET;
    let visible = ((panel[3] - crate::game::rp_renames::LIST_TOP_OFFSET - 10.0)
        / crate::game::rp_renames::LINE_H)
        .max(1.0) as usize;
    let max_scroll = renames.len().saturating_sub(visible);
    let scroll = (*crate::game::rp_renames::scroll().lock().unwrap()).min(max_scroll);

    // Determine which row was clicked.
    if my < list_top {
        return;
    }
    let row_offset = ((my - list_top) / crate::game::rp_renames::LINE_H) as usize;
    let clicked = scroll + row_offset;
    if clicked >= renames.len() {
        return;
    }

    // Select the clicked row and mark it as pending for anvil injection.
    *crate::game::rp_renames::selected().lock().unwrap() = Some(clicked);
    let name = renames[clicked].name.clone();
    *crate::game::rp_renames::pending_rename().lock().unwrap() = Some(name);
}