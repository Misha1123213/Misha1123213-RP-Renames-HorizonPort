// Wheel over the panel scrolls the list; this post-hook cannot cancel the screen event.
fn rp_renames_scroll(
    screen: &ScreenView<'_>,
    scroll: [f64; 2],
    _modifiers: u32,
) {
    use crate::game::rp_renames as m;
    if screen.menu != Some("minecraft:anvil") {
        return;
    }
    let Some(panel) = *m::panel().lock().unwrap() else {
        return;
    };
    if !m::inside(panel, screen.mouse) {
        return;
    }
    let mut s = m::scroll().lock().unwrap();
    if scroll[1] > 0.0 {
        *s = s.saturating_sub(1);
    } else if scroll[1] < 0.0 {
        *s += 1;
    }
}