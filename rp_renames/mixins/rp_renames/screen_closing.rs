fn rp_renames_screen_closing(screen: &horizon_client::mod_api::NativeScreenView<'_>) {
    use std::sync::atomic::Ordering;
    use crate::game::rp_renames as m;
    if screen.menu == Some("minecraft:anvil") {
        m::reset_scan();
        m::ANVIL_OPEN.store(false, Ordering::Relaxed);
        *m::panel().lock().unwrap() = None;
    }
}