fn rp_renames_screen_closing(screen: &ScreenView<'_>) {
    if screen.menu == Some("minecraft:anvil") {
        crate::game::rp_renames::reset_scan();
        crate::game::rp_renames::ANVIL_OPEN.store(false, std::sync::atomic::Ordering::Relaxed);
        *crate::game::rp_renames::rect().lock().unwrap() = None;
        *crate::game::rp_renames::panel().lock().unwrap() = None;
        *crate::game::rp_renames::selected().lock().unwrap() = None;
        *crate::game::rp_renames::scroll().lock().unwrap() = 0;
    }
}