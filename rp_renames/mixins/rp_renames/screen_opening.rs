fn rp_renames_screen_opening(screen: &horizon_client::mod_api::NativeScreenView<'_>) {
    use std::sync::atomic::Ordering;
    use crate::game::rp_renames as m;

    // Do not leave the overlay visible when the player switches directly
    // from the anvil to another screen. Some screen transitions do not
    // produce the expected close callback for the previous menu.
    if screen.menu != Some("minecraft:anvil") {
        m::reset_scan();
        m::ANVIL_OPEN.store(false, Ordering::Relaxed);
        *m::rect() = None;
        *m::panel() = None;
        *m::selected() = None;
        return;
    }

    m::ANVIL_OPEN.store(true, Ordering::Relaxed);
    *m::rect() = Some(screen.rect);
    *m::panel() = None;
    *m::scroll() = 0;
    *m::selected() = None;

    if let Ok(config_dir) = crate::game::Game::native_config_dir() {
        m::scan(&config_dir);
    }
}
