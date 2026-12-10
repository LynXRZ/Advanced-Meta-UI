fn dist_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let vx = bx - ax;
    let vy = by - ay;
    let wx = px - ax;
    let wy = py - ay;
    let len2 = vx * vx + vy * vy;
    let t = if len2 > 0.0 {
        ((wx * vx + wy * vy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (px - (ax + t * vx)).hypot(py - (ay + t * vy))
}

/// Renders an anti-aliased bright green "M" on a black rounded-square badge (RGBA).
pub fn render_green_m_rgba(size: u32) -> (Vec<u8>, u32, u32) {
    let s = size as f32;
    let cx = (s - 1.0) * 0.5;
    let cy = (s - 1.0) * 0.5;
    let half = s * 0.5;
    let corner_r = s * 0.22;
    let box_half = half - (s * 0.03).max(1.0);
    let half_thick = (s * 0.068).max(0.85);
    let rim_w = (s * 0.045).max(1.0);

    let p_bl = (cx - s * 0.23, cy + s * 0.24);
    let p_tl = (cx - s * 0.23, cy - s * 0.24);
    let p_mid = (cx, cy + s * 0.06);
    let p_tr = (cx + s * 0.23, cy - s * 0.24);
    let p_br = (cx + s * 0.23, cy + s * 0.24);
    let segs = [(p_bl, p_tl), (p_tl, p_mid), (p_mid, p_tr), (p_tr, p_br)];

    let mut out = vec![0u8; (size * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            let fx = x as f32;
            let fy = y as f32;

            let dx = (fx - cx).abs() - (box_half - corner_r);
            let dy = (fy - cy).abs() - (box_half - corner_r);
            let sdf_box = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - corner_r;
            let bg_alpha = (0.5 - sdf_box).clamp(0.0, 1.0);
            let border_t =
                (sdf_box + rim_w).clamp(0.0, 1.0) * (1.0 - (sdf_box + 0.5).clamp(0.0, 1.0));

            let mut min_d = f32::MAX;
            for &(a, b) in &segs {
                let d = dist_segment(fx, fy, a.0, a.1, b.0, b.1);
                if d < min_d {
                    min_d = d;
                }
            }
            let m_alpha = (0.5 - (min_d - half_thick)).clamp(0.0, 1.0);

            let (bg_r, bg_g, bg_b) = (8.0_f32, 9.0_f32, 11.0_f32);
            let (bd_r, bd_g, bd_b) = (22.0_f32, 78.0_f32, 48.0_f32);
            let (fg_r, fg_g, fg_b) = (34.0_f32, 229.0_f32, 132.0_f32);

            let r0 = bg_r * (1.0 - border_t) + bd_r * border_t;
            let g0 = bg_g * (1.0 - border_t) + bd_g * border_t;
            let b0 = bg_b * (1.0 - border_t) + bd_b * border_t;

            let idx = ((y * size + x) * 4) as usize;
            out[idx] = (r0 * (1.0 - m_alpha) + fg_r * m_alpha).round() as u8;
            out[idx + 1] = (g0 * (1.0 - m_alpha) + fg_g * m_alpha).round() as u8;
            out[idx + 2] = (b0 * (1.0 - m_alpha) + fg_b * m_alpha).round() as u8;
            out[idx + 3] = (bg_alpha * 255.0).round() as u8;
        }
    }
    (out, size, size)
}
