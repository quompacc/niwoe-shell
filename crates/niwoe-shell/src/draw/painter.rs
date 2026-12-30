use std::cell::RefCell;

use niwoe_config::Color;

use crate::{icons::IconImage, Rect};

use super::{bitmap, text::TextRenderer};

const DEFAULT_ROUNDISH_RADIUS: i32 = niwoe_tokens::Radius::DEFAULT.sm;
const CORNER_AA_SAMPLE_OFFSETS: [f32; 2] = [0.25, 0.75];

/// Draws into a premultiplied BGRA canvas. `width`, `height` and all
/// coordinates are logical; the canvas has the pixels of the current scale.
pub struct Painter<'a> {
    pub(crate) data: &'a mut [u8],
    pub(crate) width: i32,
    pub(crate) height: i32,
    /// The canvas in physical pixels.
    pub(super) px_w: i32,
    pub(super) px_h: i32,
}

impl<'a> Painter<'a> {
    pub fn new(data: &'a mut [u8], width: i32, height: i32) -> Self {
        Self {
            data,
            width,
            height,
            px_w: niwoe_ui::scale::len(width.max(0) as u32) as i32,
            px_h: niwoe_ui::scale::len(height.max(0) as u32) as i32,
        }
    }

    /// The canvas for tiny-skia, in logical coordinates.
    pub(crate) fn pixmap(&mut self) -> Option<tiny_skia::PixmapMut<'_>> {
        tiny_skia::PixmapMut::from_bytes(self.data, self.px_w as u32, self.px_h as u32)
    }

    pub fn clear(&mut self, color: Color) {
        let pixel = argb(color).to_le_bytes();
        for chunk in self.data.as_chunks_mut::<4>().0.iter_mut() {
            chunk.copy_from_slice(&pixel);
        }
    }

    /// Shared native icon cache; channel swap matches this painter's BGRA canvas.
    pub fn symbol(
        &mut self,
        symbol: niwoe_ui::effect::Symbol,
        x: i32,
        y: i32,
        color: Color,
        size: u32,
    ) {
        let color = crate::ui::tokens::bgra_color(color);
        let Some(icon) = niwoe_ui::effect::symbol_icon(symbol, color, size) else {
            return;
        };
        let Some(mut target) = self.pixmap() else {
            return;
        };
        let area = niwoe_ui::Rect {
            x,
            y,
            width: size as i32,
            height: size as i32,
        };
        niwoe_ui::effect::paint_icon(&mut target, &icon, area, size);
    }

    pub fn roundish_rect(&mut self, rect: Rect, color: Color) {
        self.roundish_rect_with_radius(rect, color, DEFAULT_ROUNDISH_RADIUS);
    }

    pub fn focus(&mut self, rect: Rect, color: Color, radius: i32) {
        if let Some(mut target) = self.pixmap() {
            niwoe_ui::effect::paint_focus(
                &mut target,
                niwoe_ui::Rect {
                    x: rect.x,
                    y: rect.y,
                    width: rect.w,
                    height: rect.h,
                },
                crate::ui::tokens::bgra_color(color),
                radius,
            );
        }
    }

    pub fn text_pair(
        &mut self,
        rect: Rect,
        title: &str,
        detail: &str,
        title_color: Color,
        detail_color: Color,
    ) {
        if let Some(mut target) = self.pixmap() {
            niwoe_ui::effect::paint_text_pair(
                &mut target,
                niwoe_ui::Rect {
                    x: rect.x,
                    y: rect.y,
                    width: rect.w,
                    height: rect.h,
                },
                title,
                detail,
                crate::ui::tokens::bgra_color(title_color),
                crate::ui::tokens::bgra_color(detail_color),
            );
        }
    }

    /// The raised ground every button has.
    pub fn button_ground(&mut self, rect: Rect, palette: niwoe_tokens::Palette) {
        let c = palette.control();
        if let Some(mut target) = self.pixmap() {
            niwoe_ui::effect::paint_button_ground(
                &mut target,
                niwoe_ui::Rect {
                    x: rect.x,
                    y: rect.y,
                    width: rect.w,
                    height: rect.h,
                },
                niwoe_tokens::Radius::DEFAULT.md,
                crate::ui::tokens::bgra_color(c.rest),
                crate::ui::tokens::bgra_color(c.rim),
            );
        }
    }

    pub fn roundish_rect_with_radius(&mut self, rect: Rect, color: Color, radius: i32) {
        self.fill_rounded_rect(rect, color, niwoe_tokens::corners::radius(radius));
    }

    /// Round ends in every layout: dots and slider bars.
    pub fn capsule(&mut self, rect: Rect, color: Color) {
        self.fill_rounded_rect(rect, color, rect.w.min(rect.h));
    }

    /// `color` over what is there; [`Painter::rect`] puts it in its place,
    /// which on glass would cut a hole for a translucent one.
    pub fn over(&mut self, rect: Rect, color: Color) {
        let Some(mut target) = self.pixmap() else {
            return;
        };
        let area = niwoe_ui::Rect {
            x: rect.x,
            y: rect.y,
            width: rect.w,
            height: rect.h,
        };
        crate::glass_kit::fill(&mut target, area, crate::ui::tokens::bgra_color(color), 0);
    }

    pub fn rect(&mut self, rect: Rect, color: Color) {
        self.rect_px(physical(rect), color);
    }

    fn rect_px(&mut self, rect: Rect, color: Color) {
        let x0 = rect.x.clamp(0, self.px_w);
        let y0 = rect.y.clamp(0, self.px_h);
        let x1 = (rect.x + rect.w).clamp(0, self.px_w);
        let y1 = (rect.y + rect.h).clamp(0, self.px_h);
        let pixel = argb(color).to_le_bytes();

        for y in y0..y1 {
            let row = (y * self.px_w * 4) as usize;
            for x in x0..x1 {
                let offset = row + (x * 4) as usize;
                self.data[offset..offset + 4].copy_from_slice(&pixel);
            }
        }
    }

    fn fill_rounded_rect(&mut self, rect: Rect, color: Color, desired_radius: i32) {
        let rect = physical(rect);
        let radius = clamped_radius(rect.w, rect.h, niwoe_ui::scale::px(desired_radius));
        if radius <= 0 {
            self.rect_px(rect, color);
            return;
        }

        let center_w = rect.w - radius * 2;
        if center_w > 0 {
            self.rect_px(
                Rect {
                    x: rect.x + radius,
                    y: rect.y,
                    w: center_w,
                    h: rect.h,
                },
                color,
            );
        }

        let side_h = rect.h - radius * 2;
        if side_h > 0 {
            self.rect_px(
                Rect {
                    x: rect.x,
                    y: rect.y + radius,
                    w: radius,
                    h: side_h,
                },
                color,
            );
            self.rect_px(
                Rect {
                    x: rect.x + rect.w - radius,
                    y: rect.y + radius,
                    w: radius,
                    h: side_h,
                },
                color,
            );
        }

        let rr = (radius * radius) as f32;
        for dy in 0..radius {
            for dx in 0..radius {
                let coverage = corner_coverage(radius, dx, dy, rr);
                if coverage == 0 {
                    continue;
                }

                let tl = (rect.x + dx, rect.y + dy);
                let tr = (rect.x + rect.w - 1 - dx, rect.y + dy);
                let bl = (rect.x + dx, rect.y + rect.h - 1 - dy);
                let br = (rect.x + rect.w - 1 - dx, rect.y + rect.h - 1 - dy);
                if coverage == 255 {
                    self.fill_pixel(tl.0, tl.1, color);
                    self.fill_pixel(tr.0, tr.1, color);
                    self.fill_pixel(bl.0, bl.1, color);
                    self.fill_pixel(br.0, br.1, color);
                } else {
                    self.blend_px(tl.0, tl.1, color, coverage);
                    self.blend_px(tr.0, tr.1, color, coverage);
                    self.blend_px(bl.0, bl.1, color, coverage);
                    self.blend_px(br.0, br.1, color, coverage);
                }
            }
        }
    }

    fn fill_pixel(&mut self, x: i32, y: i32, color: Color) {
        if x < 0 || y < 0 || x >= self.px_w || y >= self.px_h {
            return;
        }

        let offset = ((y * self.px_w + x) * 4) as usize;
        self.data[offset] = premul_component(color.b, color.a);
        self.data[offset + 1] = premul_component(color.g, color.a);
        self.data[offset + 2] = premul_component(color.r, color.a);
        self.data[offset + 3] = color.a;
    }

    pub fn stroke_rect(&mut self, rect: Rect, color: Color) {
        self.rect(
            Rect {
                x: rect.x,
                y: rect.y,
                w: rect.w,
                h: 1,
            },
            color,
        );
        self.rect(
            Rect {
                x: rect.x,
                y: rect.y + rect.h - 1,
                w: rect.w,
                h: 1,
            },
            color,
        );
        self.rect(
            Rect {
                x: rect.x,
                y: rect.y,
                w: 1,
                h: rect.h,
            },
            color,
        );
        self.rect(
            Rect {
                x: rect.x + rect.w - 1,
                y: rect.y,
                w: 1,
                h: rect.h,
            },
            color,
        );
    }

    pub fn text_centered(
        &mut self,
        font: &RefCell<Option<TextRenderer>>,
        text: &str,
        rect: Rect,
        color: Color,
    ) {
        let measured = font
            .borrow_mut()
            .as_mut()
            .map(|renderer| renderer.measure_text(text))
            .unwrap_or_else(|| text.chars().count() as i32 * 8);
        let x = rect.x + (rect.w - measured).max(0) / 2;
        let baseline = line_in(rect);
        self.text_clipped(font, text, x, baseline, rect.w, color);
    }

    pub fn text_right_aligned(
        &mut self,
        font: &RefCell<Option<TextRenderer>>,
        text: &str,
        rect: Rect,
        color: Color,
    ) {
        const RIGHT_PAD: i32 = 8;
        let measured = font
            .borrow_mut()
            .as_mut()
            .map(|renderer| renderer.measure_text(text))
            .unwrap_or_else(|| text.chars().count() as i32 * 8);
        let x = rect.x + (rect.w - measured - RIGHT_PAD).max(0);
        let baseline = line_in(rect);
        self.text_clipped(font, text, x, baseline, rect.w, color);
    }

    pub fn text_clipped(
        &mut self,
        font: &RefCell<Option<TextRenderer>>,
        text: &str,
        x: i32,
        baseline: i32,
        max_w: i32,
        color: Color,
    ) {
        if max_w <= 0 {
            return;
        }
        if let Some(renderer) = font.borrow_mut().as_mut() {
            if renderer.draw_text(self, text, x, baseline, max_w, color) {
                return;
            }
        }
        bitmap::draw_bitmap_text(self, text, x, baseline - 10, max_w, color);
    }

    /// Blend the logical pixel `(x, y)`.
    pub fn blend_pixel(&mut self, x: i32, y: i32, color: Color, alpha: u8) {
        let area = physical(Rect { x, y, w: 1, h: 1 });
        for py in area.y..area.y + area.h {
            for px in area.x..area.x + area.w {
                self.blend_px(px, py, color, alpha);
            }
        }
    }

    fn blend_px(&mut self, x: i32, y: i32, color: Color, alpha: u8) {
        if x < 0 || y < 0 || x >= self.px_w || y >= self.px_h || alpha == 0 {
            return;
        }
        let offset = ((y * self.px_w + x) * 4) as usize;
        let src_a = (u16::from(color.a) * u16::from(alpha)) / 255;
        let inv_a = 255 - src_a;

        let dst_b = u16::from(self.data[offset]);
        let dst_g = u16::from(self.data[offset + 1]);
        let dst_r = u16::from(self.data[offset + 2]);
        let dst_a = u16::from(self.data[offset + 3]);

        self.data[offset] = ((u16::from(color.b) * src_a + dst_b * inv_a) / 255) as u8;
        self.data[offset + 1] = ((u16::from(color.g) * src_a + dst_g * inv_a) / 255) as u8;
        self.data[offset + 2] = ((u16::from(color.r) * src_a + dst_r * inv_a) / 255) as u8;
        self.data[offset + 3] = (src_a + dst_a * inv_a / 255) as u8;
    }

    pub fn draw_image(&mut self, rect: Rect, image: &IconImage) {
        if image.width == 0 || image.height == 0 {
            return;
        }

        let start_x = rect.x + (rect.w - image.width as i32) / 2;
        let start_y = rect.y + (rect.h - image.height as i32) / 2;

        for src_y in 0..image.height as i32 {
            let dst_y = start_y + src_y;
            if dst_y < 0 || dst_y >= self.height {
                continue;
            }
            for src_x in 0..image.width as i32 {
                let dst_x = start_x + src_x;
                if dst_x < 0 || dst_x >= self.width {
                    continue;
                }

                let src_offset = ((src_y as u32 * image.width + src_x as u32) * 4) as usize;
                let src_b = image.bgra[src_offset];
                let src_g = image.bgra[src_offset + 1];
                let src_r = image.bgra[src_offset + 2];
                let src_a = image.bgra[src_offset + 3];
                if src_a == 0 {
                    continue;
                }

                let dst_offset = ((dst_y * self.px_w + dst_x) * 4) as usize;
                let inv_a = 255 - u16::from(src_a);
                let src_a_u16 = u16::from(src_a);
                let dst_b = u16::from(self.data[dst_offset]);
                let dst_g = u16::from(self.data[dst_offset + 1]);
                let dst_r = u16::from(self.data[dst_offset + 2]);

                self.data[dst_offset] =
                    ((u16::from(src_b) * src_a_u16 + dst_b * inv_a) / 255) as u8;
                self.data[dst_offset + 1] =
                    ((u16::from(src_g) * src_a_u16 + dst_g * inv_a) / 255) as u8;
                self.data[dst_offset + 2] =
                    ((u16::from(src_r) * src_a_u16 + dst_r * inv_a) / 255) as u8;
                self.data[dst_offset + 3] = 255;
            }
        }
    }
}

/// `rect` on the canvas, its edges on whole physical pixels.
/// The baseline of a line of the bar's text in the middle of `rect`.
pub(crate) fn line_in(rect: Rect) -> i32 {
    let area = niwoe_ui::Rect {
        x: rect.x,
        y: rect.y,
        width: rect.w,
        height: rect.h,
    };
    niwoe_ui::effect::centered_baseline(area, crate::SHELL_FONT_PX as f32)
}

fn physical(rect: Rect) -> Rect {
    let area = niwoe_ui::scale::rect(niwoe_ui::Rect {
        x: rect.x,
        y: rect.y,
        width: rect.w,
        height: rect.h,
    });
    Rect {
        x: area.x,
        y: area.y,
        w: area.width,
        h: area.height,
    }
}

fn clamped_radius(width: i32, height: i32, desired: i32) -> i32 {
    if width <= 0 || height <= 0 || desired <= 0 {
        return 0;
    }
    desired.min(width / 2).min(height / 2)
}

fn argb(color: Color) -> u32 {
    (u32::from(color.a) << 24)
        | (u32::from(premul_component(color.r, color.a)) << 16)
        | (u32::from(premul_component(color.g, color.a)) << 8)
        | u32::from(premul_component(color.b, color.a))
}

fn premul_component(component: u8, alpha: u8) -> u8 {
    ((u16::from(component) * u16::from(alpha)) / 255) as u8
}

fn corner_coverage(radius: i32, dx: i32, dy: i32, rr: f32) -> u8 {
    if radius <= 1 {
        let cx = radius as f32 - (dx as f32 + 0.5);
        let cy = radius as f32 - (dy as f32 + 0.5);
        return if cx * cx + cy * cy <= rr { 255 } else { 0 };
    }

    let mut inside = 0u8;
    for sy in CORNER_AA_SAMPLE_OFFSETS {
        for sx in CORNER_AA_SAMPLE_OFFSETS {
            let cx = radius as f32 - (dx as f32 + sx);
            let cy = radius as f32 - (dy as f32 + sy);
            if cx * cx + cy * cy <= rr {
                inside += 1;
            }
        }
    }
    match inside {
        0 => 0,
        4 => 255,
        _ => ((u16::from(inside) * 255) / 4) as u8,
    }
}

#[cfg(test)]
#[path = "painter_tests.rs"]
mod tests;
