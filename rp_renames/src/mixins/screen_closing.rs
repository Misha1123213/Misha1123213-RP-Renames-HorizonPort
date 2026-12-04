fn rp_renames_screen_closing(screen: &ScreenView<'_>) {
    use std::sync::atomic::Ordering;
    use crate::game::rp_renames as m;
    if screen.menu == Some("minecraft:anvil") {
        m::reset_scan();
        m::ANVIL_OPEN.store(false, Ordering::Relaxed);
        *m::rect().lock().unwrap() = None;
        *m::panel().lock().unwrap() = None;
        *m::selected().lock().unwrap() = None;
        *m::scroll().lock().unwrap() = 0;
    }
}