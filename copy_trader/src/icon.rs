/// Renders an anti-aliased bright green "C" on a dark rounded-square badge (RGBA).
pub fn render_green_c_rgba(size: u32) -> (Vec<u8>, u32, u32) {
    let s = size as f32;
    let cx = (s - 1.0) * 0.5;
    let cy = (s - 1.0) * 0.5;
    let half = s * 0.5;
    let corner_r = s * 0.22;
    let box_half = half - 1.0;

    let r_outer = s * 0.34;
    let r_inner = s * 0.19;
    let r_mid = (r_outer + r_inner) * 0.5;
    let half_thick = (r_outer - r_inner) * 0.5;
    let gap_angle = 42.0_f32.to_radians();

    let cap1_x = cx + r_mid * gap_angle.cos();
    let cap1_y = cy + r_mid * gap_angle.sin();
    let cap2_x = cx + r_mid * (-gap_angle).cos();
    let cap2_y = cy + r_mid * (-gap_angle).sin();

    let mut out = vec![0u8; (size * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            let fx = x as f32;
            let fy = y as f32;

            let dx = (fx - cx).abs() - (box_half - corner_r);
            let dy = (fy - cy).abs() - (box_half - corner_r);
            let sdf_box = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - corner_r;
            let bg_alpha = (0.5 - sdf_box).clamp(0.0, 1.0);

            let border_t = (sdf_box + s * 0.07).clamp(0.0, 1.0) * (1.0 - (sdf_box + 0.5).clamp(0.0, 1.0));

            let vx = fx - cx;
            let vy = fy - cy;
            let ang = vy.atan2(vx).abs();
            let dist_center = vx.hypot(vy);
            let sdf_c = if ang >= gap_angle {
                (dist_center - r_mid).abs() - half_thick
            } else {
                let d1 = (fx - cap1_x).hypot(fy - cap1_y) - half_thick;
                let d2 = (fx - cap2_x).hypot(fy - cap2_y) - half_thick;
                d1.min(d2)
            };
            let c_alpha = (0.5 - sdf_c).clamp(0.0, 1.0);

            let (bg_r, bg_g, bg_b) = (18.0_f32, 25.0_f32, 32.0_f32);
            let (bd_r, bd_g, bd_b) = (30.0_f32, 90.0_f32, 58.0_f32);
            let (fg_r, fg_g, fg_b) = (34.0_f32, 229.0_f32, 132.0_f32);

            let r0 = bg_r * (1.0 - border_t) + bd_r * border_t;
            let g0 = bg_g * (1.0 - border_t) + bd_g * border_t;
            let b0 = bg_b * (1.0 - border_t) + bd_b * border_t;

            let r = (r0 * (1.0 - c_alpha) + fg_r * c_alpha).round() as u8;
            let g = (g0 * (1.0 - c_alpha) + fg_g * c_alpha).round() as u8;
            let b = (b0 * (1.0 - c_alpha) + fg_b * c_alpha).round() as u8;
            let a = (bg_alpha * 255.0).round() as u8;

            let idx = ((y * size + x) * 4) as usize;
            out[idx] = r;
            out[idx + 1] = g;
            out[idx + 2] = b;
            out[idx + 3] = a;
        }
    }
    (out, size, size)
}
