fn rp_renames_screen_opening(screen: &horizon_client::mod_api::NativeScreenView<'_>) {
    use std::sync::atomic::Ordering;
    use crate::game::rp_renames as m;

    // Do not leave the overlay visible when the player switches directly
    // from the anvil to another screen. Some screen transitions do not
    // produce the expected close callback for the previous menu.
    if screen.menu != Some("minecraft:anvil") {
        m::reset_scan();
        m::ANVIL_OPEN.store(false, Ordering::Relaxed);
        *m::rect().lock().unwrap() = None;
        *m::panel().lock().unwrap() = None;
        *m::selected().lock().unwrap() = None;
        return;
    }

    m::ANVIL_OPEN.store(true, Ordering::Relaxed);
    *m::rect().lock().unwrap() = Some(screen.rect);
    *m::panel().lock().unwrap() = None;
    *m::scroll().lock().unwrap() = 0;
    *m::selected().lock().unwrap() = None;

    if let Ok(config_dir) = crate::game::Game::native_config_dir() {
        m::scan(&config_dir);
    }
}
