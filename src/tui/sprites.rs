//! Zero-allocation integer box-filtered `2x2` quadrant sprite rasterizer.

use crate::core::SpriteMask;

use super::surface::{Color, ScreenBuffer, Style};

const QUADS: [char; 16] = [
    ' ', '▗', '▖', '▄', '▝', '▐', '▞', '▟', '▘', '▚', '▌', '▙', '▀', '▜', '▛', '█',
];

/// Samples `mask` into `draw_w x draw_h` Unicode quadrant cells at `(x0, y0)` on `bg`.
#[allow(clippy::too_many_arguments)]
pub fn render_sprite(
    buf: &mut ScreenBuffer,
    mask: SpriteMask,
    x0: u16,
    y0: u16,
    draw_w: u16,
    draw_h: u16,
    style: Style,
    bg: Color,
) {
    if draw_w == 0 || draw_h == 0 || mask.width == 0 || mask.height == 0 {
        return;
    }
    let expected = (mask.width as usize).saturating_mul(mask.height as usize);
    if mask.samples.len() < expected {
        return;
    }
    let pw = (draw_w as u64) * 2;
    let ph = (draw_h as u64) * 2;
    let pad_top = u64::from(draw_h >= 3);
    let inner_ph = ph.saturating_sub(pad_top);
    let sw = mask.width as u64;
    let sh = mask.height as u64;
    let thresh = mask.threshold as u64;
    let filled_style = style.with_bg(bg);
    let empty_style = Style::plain().with_bg(bg);

    for row in 0..draw_h {
        let py_top = (row as u64) * 2;
        let py_bot = py_top + 1;
        for col in 0..draw_w {
            let px_left = (col as u64) * 2;
            let px_right = px_left + 1;
            let mut bits = 0usize;
            if py_top >= pad_top {
                let sy = py_top - pad_top;
                if sample_filled(mask, sw, sh, px_left, sy, pw, inner_ph, thresh) {
                    bits |= 8;
                }
                if sample_filled(mask, sw, sh, px_right, sy, pw, inner_ph, thresh) {
                    bits |= 4;
                }
            }
            if py_bot >= pad_top {
                let sy = py_bot - pad_top;
                if sample_filled(mask, sw, sh, px_left, sy, pw, inner_ph, thresh) {
                    bits |= 2;
                }
                if sample_filled(mask, sw, sh, px_right, sy, pw, inner_ph, thresh) {
                    bits |= 1;
                }
            }
            if bits != 0 {
                buf.put(x0 + col, y0 + row, QUADS[bits], filled_style);
            } else {
                buf.put(x0 + col, y0 + row, ' ', empty_style);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
#[inline]
fn sample_filled(
    mask: SpriteMask,
    sw: u64,
    sh: u64,
    px: u64,
    py: u64,
    pw: u64,
    ph: u64,
    threshold: u64,
) -> bool {
    let x_lo = px * sw;
    let x_hi = (px + 1) * sw;
    let y_lo = py * sh;
    let y_hi = (py + 1) * sh;

    let sx_start = x_lo / pw;
    let sx_end = x_hi.div_ceil(pw).min(sw);
    let sy_start = y_lo / ph;
    let sy_end = y_hi.div_ceil(ph).min(sh);

    let mut weighted_sum = 0u64;
    let mut total_weight = 0u64;

    for sy in sy_start..sy_end {
        let oy = (sy + 1).saturating_mul(ph).min(y_hi) - sy.saturating_mul(ph).max(y_lo);
        let row_base = (sy * sw) as usize;
        for sx in sx_start..sx_end {
            let ox = (sx + 1).saturating_mul(pw).min(x_hi) - sx.saturating_mul(pw).max(x_lo);
            let w = ox * oy;
            weighted_sum += w * (mask.samples[row_base + sx as usize] as u64);
            total_weight += w;
        }
    }

    total_weight > 0 && weighted_sum * 10 >= total_weight * threshold
}
