//! 程序图标：时钟 + 未确认角标。
//!
//! 纯像素绘制，不依赖任何图片资源；托盘图标与窗口图标共用。

pub const ICON_SIZE: u32 = 64;

/// 3×5 点阵数字（bit2 为最左列）。
const DIGITS: [[u8; 5]; 10] = [
    [0b111, 0b101, 0b101, 0b101, 0b111],
    [0b010, 0b110, 0b010, 0b010, 0b111],
    [0b111, 0b001, 0b111, 0b100, 0b111],
    [0b111, 0b001, 0b111, 0b001, 0b111],
    [0b101, 0b101, 0b111, 0b001, 0b001],
    [0b111, 0b100, 0b111, 0b001, 0b111],
    [0b111, 0b100, 0b111, 0b101, 0b111],
    [0b111, 0b001, 0b001, 0b001, 0b001],
    [0b111, 0b101, 0b111, 0b101, 0b111],
    [0b111, 0b101, 0b111, 0b001, 0b111],
];

type Rgba = [u8; 4];

/// 生成 RGBA 图标（`ICON_SIZE`×`ICON_SIZE`）。`badge` > 0 时右上角画红色数字角标。
pub fn clock_icon(badge: usize) -> Vec<u8> {
    let n = ICON_SIZE as i32;
    let mut px = vec![0u8; (n * n * 4) as usize];
    let bg: Rgba = [36, 66, 132, 255];
    let white: Rgba = [255, 255, 255, 255];
    let c = n as f32 / 2.0;

    for y in 0..n {
        for x in 0..n {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            if in_round_rect(fx, fy, n as f32, 13.0) {
                blend(&mut px, x, y, bg);
            }
            let d = ((fx - c).powi(2) + (fy - c).powi(2)).sqrt();
            if (19.5..=23.0).contains(&d) {
                blend(&mut px, x, y, white);
            }
        }
    }
    line(&mut px, c, c, c, c - 14.0, 1.6, white);
    line(&mut px, c, c, c + 10.0, c + 5.0, 1.8, white);
    disc(&mut px, c, c, 2.4, white);

    if badge > 0 {
        draw_badge(&mut px, badge);
    }
    px
}

/// 窗口图标数据。
pub fn window_icon() -> eframe::egui::IconData {
    eframe::egui::IconData {
        rgba: clock_icon(0),
        width: ICON_SIZE,
        height: ICON_SIZE,
    }
}

fn draw_badge(px: &mut [u8], count: usize) {
    let (cx, cy, r) = (47.0f32, 17.0f32, 15.0f32);
    let red: Rgba = [230, 57, 53, 255];
    let white: Rgba = [255, 255, 255, 255];
    disc(px, cx, cy, r, red);

    let text = count.min(99).to_string();
    let scale = 3.0f32;
    let w = text.len() as f32 * 3.0 * scale + (text.len() as f32 - 1.0) * scale;
    let h = 5.0 * scale;
    let mut x0 = cx - w / 2.0;
    let y0 = cy - h / 2.0;
    for ch in text.chars() {
        let glyph = DIGITS[ch.to_digit(10).unwrap_or(0) as usize];
        for (row, bits) in glyph.iter().enumerate() {
            for col in 0..3 {
                if (bits >> (2 - col)) & 1 == 1 {
                    let sx = x0 + col as f32 * scale;
                    let sy = y0 + row as f32 * scale;
                    for dy in 0..scale as i32 {
                        for dx in 0..scale as i32 {
                            blend(
                                px,
                                (sx + dx as f32) as i32,
                                (sy + dy as f32) as i32,
                                white,
                            );
                        }
                    }
                }
            }
        }
        x0 += 4.0 * scale;
    }
}

fn in_round_rect(x: f32, y: f32, size: f32, r: f32) -> bool {
    let (cx, cy) = (size / 2.0, size / 2.0);
    let dx = (x - cx).abs() - (cx - r);
    let dy = (y - cy).abs() - (cy - r);
    if dx <= 0.0 || dy <= 0.0 {
        true
    } else {
        (dx * dx + dy * dy) <= r * r
    }
}

fn blend(px: &mut [u8], x: i32, y: i32, color: Rgba) {
    let n = ICON_SIZE as i32;
    if x < 0 || y < 0 || x >= n || y >= n {
        return;
    }
    let i = ((y * n + x) * 4) as usize;
    let a = color[3] as f32 / 255.0;
    for k in 0..3 {
        let dst = px[i + k] as f32;
        px[i + k] = (dst * (1.0 - a) + color[k] as f32 * a).round().clamp(0.0, 255.0) as u8;
    }
    px[i + 3] = 255;
}

fn disc(px: &mut [u8], cx: f32, cy: f32, r: f32, color: Rgba) {
    let (x0, x1) = ((cx - r - 1.0) as i32, (cx + r + 1.0) as i32);
    let (y0, y1) = ((cy - r - 1.0) as i32, (cy + r + 1.0) as i32);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            if (fx - cx).powi(2) + (fy - cy).powi(2) <= r * r {
                blend(px, x, y, color);
            }
        }
    }
}

fn line(px: &mut [u8], ax: f32, ay: f32, bx: f32, by: f32, half: f32, color: Rgba) {
    let (x0, x1) = ((ax.min(bx) - half - 1.0) as i32, (ax.max(bx) + half + 1.0) as i32);
    let (y0, y1) = ((ay.min(by) - half - 1.0) as i32, (ay.max(by) + half + 1.0) as i32);
    let (vx, vy) = (bx - ax, by - ay);
    let len2 = vx * vx + vy * vy;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let t = if len2 > 0.0 {
                (((fx - ax) * vx + (fy - ay) * vy) / len2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let (dx, dy) = (fx - (ax + vx * t), fy - (ay + vy * t));
            if dx * dx + dy * dy <= half * half {
                blend(px, x, y, color);
            }
        }
    }
}
