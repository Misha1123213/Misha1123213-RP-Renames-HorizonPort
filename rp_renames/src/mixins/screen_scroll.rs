// Wheel over the panel scrolls the list; this post-hook cannot cancel the screen event.
fn rp_renames_scroll(
    screen: &ScreenView<'_>,
    scroll: [f64; 2],
    _modifiers: u32,
) {
    if screen.menu != Some("minecraft:anvil") {
        return;
    }
    let Some(panel) = *crate::game::rp_renames::panel().lock().unwrap() else {
        return;
    };
    if !crate::game::rp_renames::inside(panel, screen.mouse) {
        return;
    }
    let mut s = crate::game::rp_renames::scroll().lock().unwrap();
    if scroll[1] > 0.0 {
        *s = s.saturating_sub(1);
    } else if scroll[1] < 0.0 {
        *s += 1;
    }
}