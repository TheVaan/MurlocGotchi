//! Task 8 demo: a seven-segment clock (time, date, weekday) drawn from RTC values.
//!
//! There is no font in the spike, so digits are built from rectangles. Only the clock area
//! is redrawn and flushed, once per second.
use crate::display::{rgb565, Display, Rect};
use murlocgotchi_hw_drivers::pcf85063::DateTime;

/// Segment bits: a top, b top right, c bottom right, d bottom, e bottom left, f top left,
/// g middle.
const DIGITS: [u8; 10] = [63, 6, 91, 79, 102, 109, 125, 7, 127, 111];

/// Seven-segment digit in the box `(x, y, w, h)` with segment thickness `t`.
fn digit(d: &mut Display, x: i32, y: i32, w: i32, h: i32, t: i32, value: u8, color: u16) {
    let mask = DIGITS[value as usize % 10];
    let vh = (h - 3 * t) / 2; // height of one vertical segment
    let seg = |d: &mut Display, bit: u8, sx: i32, sy: i32, sw: i32, sh: i32| {
        if mask & (1 << bit) != 0 {
            d.fill_rect(sx, sy, sw, sh, color);
        }
    };
    seg(d, 0, x + t, y, w - 2 * t, t); // a
    seg(d, 1, x + w - t, y + t, t, vh); // b
    seg(d, 2, x + w - t, y + 2 * t + vh, t, vh); // c
    seg(d, 3, x + t, y + h - t, w - 2 * t, t); // d
    seg(d, 4, x, y + 2 * t + vh, t, vh); // e
    seg(d, 5, x, y + t, t, vh); // f
    seg(d, 6, x + t, y + t + vh, w - 2 * t, t); // g
}

/// Draw `value` with `digits` seven-segment digits (14 x 24 px) at (x, y): feedback numbers
/// without a font. Returns the area covered.
pub fn draw_number(d: &mut Display, x: i32, y: i32, value: u32, digits: usize, color: u16) -> Rect {
    let mut v = value;
    for i in (0..digits).rev() {
        digit(d, x + i as i32 * 20, y, 14, 24, 3, (v % 10) as u8, color);
        v /= 10;
    }
    Rect::new(x, y, digits as i32 * 20, 24)
}

fn two_digits(d: &mut Display, x: i32, y: i32, w: i32, h: i32, t: i32, gap: i32, v: u8, c: u16) -> i32 {
    digit(d, x, y, w, h, t, v / 10, c);
    digit(d, x + w + gap, y, w, h, t, v % 10, c);
    x + 2 * w + gap
}

/// Draws the clock for `dt` (already in the display's time zone) and returns the dirty
/// rectangle. `valid` = false paints the status marker red (RTC unreadable or not set).
pub fn draw(d: &mut Display, dt: &DateTime, valid: bool) -> Rect {
    let area = Rect::new(30, 96, 406, 270);
    d.fill_rect(area.x0, area.y0, area.x1 - area.x0, area.y1 - area.y0, rgb565(0, 0, 0));

    // Status marker above the weekday row: green = RTC valid, red = invalid/unreadable.
    let marker = if valid { rgb565(40, 220, 40) } else { rgb565(255, 40, 40) };
    d.fill_rect(223, 100, 20, 8, marker);

    // Weekday row: seven boxes (Sunday first), the current day filled.
    for i in 0..7 {
        let x = 163 + i * 20;
        let on = i as u8 == dt.weekday;
        d.fill_rect(x, 124, 16, 10, if on { rgb565(255, 200, 0) } else { rgb565(50, 50, 50) });
    }

    // HH:MM:SS, 44 x 84 px digits.
    let (w, h, t, gap, y) = (44, 84, 8, 10, 160);
    let white = rgb565(255, 255, 255);
    let mut x = 62;
    x = two_digits(d, x, y, w, h, t, gap, dt.hour, white) + 8;
    d.fill_rect(x, y + 24, 8, 8, white);
    d.fill_rect(x, y + 52, 8, 8, white);
    x += 8 + 8;
    x = two_digits(d, x, y, w, h, t, gap, dt.minute, white) + 8;
    d.fill_rect(x, y + 24, 8, 8, white);
    d.fill_rect(x, y + 52, 8, 8, white);
    x += 8 + 8;
    two_digits(d, x, y, 44, h, t, gap, dt.second, rgb565(160, 160, 160));

    // Date YYYY-MM-DD, 22 x 42 px digits.
    let (w, h, t, gap, y) = (22, 42, 4, 6, 276);
    let cyan = rgb565(90, 200, 255);
    let mut x = 103;
    x = two_digits(d, x, y, w, h, t, gap, (dt.year / 100) as u8, cyan) + 8;
    x = two_digits(d, x, y, w, h, t, gap, (dt.year % 100) as u8, cyan) + 8;
    d.fill_rect(x, y + 19, 10, 4, cyan);
    x += 18;
    x = two_digits(d, x, y, w, h, t, gap, dt.month, cyan) + 8;
    d.fill_rect(x, y + 19, 10, 4, cyan);
    x += 18;
    two_digits(d, x, y, w, h, t, gap, dt.day, cyan);

    area
}
