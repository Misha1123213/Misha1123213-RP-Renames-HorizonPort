// Fallback: когда игрок нажимает любую клавишу в наковальне и есть
// pending rename (выбран через клик по панели), не отменяем ввод —
// anvil_update подменит введённый символ на выбранное имя.
fn rp_renames_screen_key_pressed_pre(
    screen: &ScreenView<'_>,
    _key: &str,
    _repeat: bool,
    _modifiers: u32,
    canceled: &mut bool,
) {
    if screen.menu != Some("minecraft:anvil") {
        return;
    }
    if !crate::game::rp_renames::ANVIL_OPEN.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    let pending = crate::game::rp_renames::pending_rename().lock().unwrap();
    if pending.is_some() {
        // Не отменяем ввод — anvil_update сработает и подменит имя
        *canceled = false;
    }
}