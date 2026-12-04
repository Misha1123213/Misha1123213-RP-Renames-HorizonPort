// The renames panel, drawn over the anvil screen (the hud hook fires over
// menus too, in the same GUI pixel space the screen reports).
fn rp_renames_hud(
    game: &mut crate::game::Game<'_>,
    batch: &mut horizon_client::mod_api::HudBatch,
    corners: &mut horizon_client::mod_api::Corners,
) {
    use std::sync::atomic::Ordering;
    use crate::game::rp_renames as m;

    if !game.native_on(m::ID) || !m::ANVIL_OPEN.load(Ordering::Relaxed) {
        return;
    }

    let Some(anvil) = *m::rect().lock().unwrap() else {
        return;
    };
    let screen_w = corners
        .place(horizon_client::extras::Corner::TopRight, 0.0, 0.0)
        .0
        + 8.0;
    let panel = m::panel_rect(anvil, screen_w);
    *m::panel().lock().unwrap() = Some(panel);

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

    // Selected CIT entries get an enlarged resolved item icon. Selected
    // CEM/ETF entity entries are routed to Horizon's mob renderer.
    let selected = *m::selected().lock().unwrap();
    if let Some(rename) = selected.and_then(|index| renames.get(index)) {
        if let Some(entity) = rename.entity.as_deref() {
            draw_cem_mob_preview(
                game,
                batch,
                entity,
                &rename.name,
                panel[0] + panel[2] - 48.0,
                panel[1] + 2.0,
                panel[0] + panel[2] - 4.0,
                panel[1] + 38.0,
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
    let scroll = (*m::scroll().lock().unwrap()).min(max_scroll);
    let sel = *m::selected().lock().unwrap();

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

/// Render the selected CEM target with Horizon's own mob/CEM renderer.
/// The CEM model and texture overrides are loaded from the active resource
/// packs by Horizon, so this uses the same rendering path as in-world mobs.
fn draw_cem_mob_preview(
    game: &crate::game::Game<'_>,
    batch: &mut horizon_client::mod_api::HudBatch,
    entity: &str,
    custom_name: &str,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
) {
    use horizon_core::geometry::Vec3;
    use horizon_client::mobs::{Mob, cem_anim, render};
    let Some(kind) = game.res.mob_types().get(entity).cloned() else {
        game.native_text(
            batch,
            entity.rsplit(':').next().unwrap_or(entity),
            [x0 + 2.0, y0 + 12.0],
            0xFF_FF_FF_FF,
            false,
        );
        return;
    };

    let mut mob = Mob::new(0, kind, Vec3::ZERO, 0.0);
    // ETF/EMF select random textures and CEM models using the entity's name.
    mob.custom_name = Some(custom_name.to_string());

    // A standalone preview mob has no world tick to choose ETF random
    // textures. Seed the same selection pipeline with neutral surroundings;
    // name-based rules (the important part for rename previews) still apply.
    {
        let data = game.res.mob_data();
        let textures = data.random_textures.read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let seen = horizon_client::mobs::random_textures::Seen {
            biome: None,
            y: 64,
            blocks: Vec::new(),
            moon_phase: 0,
            day_time: 0,
            weather: horizon_optifine::random::Weather::Clear,
        };
        horizon_client::mobs::random_textures::choose(
            &mut mob,
            &textures,
            data,
            Some(seen),
            0,
        );
    }

    mob.body_yaw = 180.0;
    mob.previous_body_yaw = mob.body_yaw;
    mob.head_yaw = mob.body_yaw;
    mob.previous_head_yaw = mob.head_yaw;
    mob.hurt_time = 0;
    mob.death_time = 0;

    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let x_angle = ((cx - game.cursor.0) / 40.0).atan();
    let y_angle = ((cy - game.cursor.1) / 40.0).atan();
    mob.body_yaw = 180.0 + x_angle * 20.0;
    mob.previous_body_yaw = mob.body_yaw;
    mob.head_yaw = mob.body_yaw + x_angle * 20.0;
    mob.previous_head_yaw = mob.head_yaw;
    mob.head_pitch = -y_angle * 20.0;
    mob.previous_head_pitch = mob.head_pitch;

    let camera = glam::DVec3::ZERO;
    let atlas = &game.gui.atlas;
    let lookup = |name: &str| atlas.sprites.get(name).map(|r| [r.u0, r.v0, r.u1, r.v1]);
    let mut verts = Vec::new();
    cem_anim::in_gui(|| {
        render::render_with(
            &mob,
            1.0,
            camera,
            &lookup,
            240 | 240 << 8,
            game.res.mob_data(),
            &[],
            &mut verts,
        );
    });

    let height = mob.kind.height as f32;
    let size = (y1 - y0) / height.max(1.0) * 0.82;
    let gui = glam::Mat4::from_translation(glam::Vec3::new(cx, cy, 0.0))
        * glam::Mat4::from_scale(glam::Vec3::new(size, size, -size))
        * glam::Mat4::from_translation(glam::Vec3::new(0.0, height / 2.0 + 0.15, 0.0))
        * glam::Mat4::from_rotation_z(std::f32::consts::PI)
        * glam::Mat4::from_rotation_x((y_angle * 20.0).to_radians());
    let mut quads: Vec<(f32, [[f32; 2]; 4], [[f32; 2]; 4], u32)> = Vec::new();
    for q in verts.as_chunks::<4>().0 {
        let p: [glam::Vec3; 4] =
            std::array::from_fn(|i| gui.transform_point3(glam::Vec3::from_array(q[i].pos)));
        let n = (p[1] - p[0]).cross(p[2] - p[0]);
        if n.z >= 0.0 {
            continue;
        }
        let n = n.normalize_or_zero();
        let shade = (0.55 + 0.45 * -n.z - 0.15 * n.y).clamp(0.4, 1.0);
        let c = q[0].color;
        let ch = |shift: u32| ((((c >> shift) & 255) as f32 * shade) as u32) << shift;
        let color = (c & 0xFF00_0000) | ch(0) | ch(8) | ch(16);
        let depth = p.iter().map(|v| v.z).sum::<f32>() / 4.0;
        quads.push((
            depth,
            p.map(|v| [v.x, v.y]),
            std::array::from_fn(|i| q[i].uv),
            color,
        ));
    }
    quads.sort_by(|a, b| a.0.total_cmp(&b.0));
    let start = batch.vertices.len();
    for (_, p, uv, color) in quads {
        batch.quad(p, uv, color);
    }
    batch.clip_since(start, x0, y0, x1, y1);
}
