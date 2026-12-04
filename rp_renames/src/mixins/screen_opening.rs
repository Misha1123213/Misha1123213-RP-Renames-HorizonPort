fn rp_renames_screen_opening(screen: &ScreenView<'_>) {

    // Do not leave the overlay visible when the player switches directly
    // from the anvil to another screen. Some screen transitions do not
    // produce the expected close callback for the previous menu.
    if screen.menu != Some("minecraft:anvil") {
        crate::game::rp_renames::reset_scan();
        crate::game::rp_renames::ANVIL_OPEN.store(false, std::sync::atomic::Ordering::Relaxed);
        *crate::game::rp_renames::rect().lock().unwrap() = None;
        *crate::game::rp_renames::panel().lock().unwrap() = None;
        *crate::game::rp_renames::selected().lock().unwrap() = None;
        return;
    }

    crate::game::rp_renames::ANVIL_OPEN.store(true, std::sync::atomic::Ordering::Relaxed);
    *crate::game::rp_renames::rect().lock().unwrap() = Some(screen.rect);
    *crate::game::rp_renames::panel().lock().unwrap() = None;
    *crate::game::rp_renames::scroll().lock().unwrap() = 0;
    *crate::game::rp_renames::selected().lock().unwrap() = None;

    if let Ok(config_dir) = crate::game::Game::native_config_dir() {
        crate::game::rp_renames::scan(&config_dir);
    }
}
