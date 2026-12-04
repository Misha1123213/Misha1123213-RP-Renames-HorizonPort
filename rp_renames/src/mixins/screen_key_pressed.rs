// Fallback: когда игрок нажимает любую клавишу в наковальне и есть
// pending rename (выбран через клик по панели), применяем его в поле
// ввода наковальни. PRE-хук позволяет отменить ввод самой клавиши,
// чтобы она не попала в текстовое поле.
fn rp_renames_screen_key_pressed_pre(
    screen: &ScreenView<'_>,
    key: &str,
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
    if let Some(name) = pending.as_ref() {
        if !name.is_empty() {
            // Отменяем ввод клавиши — применяем pending rename вместо неё
            *canceled = true;
            drop(pending);
            *crate::game::rp_renames::pending_rename().lock().unwrap() = None;
            *crate::game::rp_renames::selected().lock().unwrap() = None;
        }
    }
}