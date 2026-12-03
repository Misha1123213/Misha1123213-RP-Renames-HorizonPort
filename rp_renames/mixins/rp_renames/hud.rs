// The renames panel, drawn over the anvil screen (the hud hook fires over
// menus too, in the same GUI pixel space the screen reports).
fn rp_renames_hud(
    game: &mut crate::game::Game<'_>,
    batch: &mut horizon_client::mod_api::HudBatch,
    corners: &mut horizon_client::mod_api::Corners,
) {
    use std::sync::atomic::Ordering;
    let m = crate::game::rp_renames;

    if !game.native_on(m::ID) || !m::ANVIL_OPEN.load(Ordering::Relaxed) {
        return;
    }

    let Some(anvil) = *m::rect() else {
        return;
    };
    let screen_w = corners
        .place(horizon_client_lib::extras_hud::Corner::TopRight, 0.0, 0.0)
        .0
        + 8.0;
    let panel = m::panel_rect(anvil, screen_w);
    *m::panel() = Some(panel);

    // Panel background and border.
    game.native_fill(batch, panel, 0xE0_11_14_1B);
    let b = 0xFF_3A_43_56;
    game.native_fill(batch, [panel[0], panel[1], panel[2], 1.0], b);
    game.native_fill(batch, [panel[0], panel[1] + panel[3] - 1.0, panel[2], 1.0], b);
    game.native_fill(batch, [panel[0], panel[1], 1.0, panel[3]], b);
    game.native_fill(batch, [panel[0] + panel[2] - 1.0, panel[1], 1.0, panel[3]], b);

    let renames = m::current_renames(game);
    game.native_text(
        batch,
        &format!("Renames ({})", renames.len()),
        [panel[0] + 5.0, panel[1] + 4.0],
        0xFF_FF_FF_FF,
        true,
    );

    // Selected CIT entries get an enlarged resolved item icon. For CEM
    // entries, use Horizon's real depth-buffered, cursor-rotated player model
    // preview instead: it shows the player's currently equipped appearance.
    // This is an equipment-on-player preview, not yet the selected mob's CEM.
    if let Some(rename) = (*m::selected()).and_then(|index| renames.get(index)) {
        if rename.entity.is_some() {
            game.draw_player_preview(
                batch,
                panel[0] + panel[2] - 48.0,
                panel[1] + 2.0,
                panel[0] + panel[2] - 4.0,
                panel[1] + 38.0,
                18.0,
                0.0,
            );
        } else {
            let preview_item = rename.preview_item.as_deref().unwrap_or(&rename.item);
            if !preview_item.is_empty() && preview_item != "*" {
                let x = panel[0] + panel[2] - 36.0;
                let y = panel[1] + 2.0;
                let start = batch.vertices.len();
                let stack = rename.preview_stack(game);
                game.draw_item_model(batch, &stack, x + 8.0, y + 8.0);
                batch.scale_since(start, x + 16.0, y + 16.0, 2.0, 2.0);
            }
        }
    }

    if renames.is_empty() {
        game.native_text(
            batch,
            "No renames found.",
            [panel[0] + 5.0, panel[1] + 18.0],
            0xFF_9A_A4_B8,
            false,
        );
        game.native_text(
            batch,
            "See config/rp_renames/",
            [panel[0] + 5.0, panel[1] + 30.0],
            0xFF_9A_A4_B8,
            false,
        );
        game.native_text(
            batch,
            "renames.txt",
            [panel[0] + 5.0, panel[1] + 41.0],
            0xFF_9A_A4_B8,
            false,
        );
        return;
    }

    let list_top = panel[1] + m::LIST_TOP_OFFSET;
    let visible = ((panel[3] - m::LIST_TOP_OFFSET - 10.0) / m::LINE_H).max(1.0) as usize;
    let max_scroll = renames.len().saturating_sub(visible);
    let scroll = (*m::scroll()).min(max_scroll);
    let sel = *m::selected();

    for (i, r) in renames.iter().enumerate().skip(scroll).take(visible) {
        let y = list_top + (i - scroll) as f32 * m::LINE_H;
        if Some(i) == sel {
            game.native_fill(batch, [panel[0] + 2.0, y - 1.0, panel[2] - 4.0, m::LINE_H], 0x40_FF_FF_FF);
        }

        // Draw the real resolved Minecraft item model, not a placeholder glyph.
        // Empty/unknown item identifiers still leave the rename text selectable.
        let preview_item = r.preview_item.as_deref().unwrap_or(&r.item);
        if !preview_item.is_empty() && !preview_item.starts_with('#') && preview_item != "*" {
            let stack = r.preview_stack(game);
            game.draw_item_model(batch, &stack, panel[0] + 4.0, y);
        }

        let full_name = if let Some(entity) = r.entity.as_deref() {
            format!("{} · {}", r.name, entity.rsplit(':').next().unwrap_or(entity))
        } else {
            r.name.clone()
        };
        let name = if full_name.chars().count() > 15 {
            format!("{}…", full_name.chars().take(14).collect::<String>())
        } else {
            full_name
        };
        game.native_text(
            batch,
            &name,
            [panel[0] + 23.0, y + 4.0],
            0xFF_CF_D6_E4,
            false,
        );
    }

    if max_scroll > 0 {
        game.native_text(
            batch,
            &format!("{}..{} of {}", scroll + 1, (scroll + visible).min(renames.len()), renames.len()),
            [panel[0] + 5.0, panel[1] + panel[3] - 10.0],
            0xFF_7E_88_9C,
            false,
        );
    }
}