//! Touch support for task 7: INT latch (CST9217 INT on GPIO 11, active low) and a paint test.
//!
//! INT is counted by a GPIO interrupt (falling edge), so short INT pulses are not missed
//! while the render loop is busy. The touch report is only read after INT fired.
use crate::display::{rgb565, Display, Rect};
use core::cell::RefCell;
use core::sync::atomic::{AtomicU32, Ordering};
use critical_section::Mutex;
use esp_hal::{
    gpio::{Event, Input, Io},
    handler, ram,
};
use murlocgotchi_hw_drivers::co5300::{HEIGHT, WIDTH};
use murlocgotchi_hw_drivers::cst9217::Point;
use murlocgotchi_hw_drivers::gesture::{Gesture, GestureDetector};

static INT_PIN: Mutex<RefCell<Option<Input<'static>>>> = Mutex::new(RefCell::new(None));
static EDGES: AtomicU32 = AtomicU32::new(0);

#[handler]
#[ram]
fn on_touch_int() {
    critical_section::with(|cs| {
        if let Some(pin) = INT_PIN.borrow_ref_mut(cs).as_mut() {
            pin.clear_interrupt();
        }
    });
    EDGES.fetch_add(1, Ordering::Relaxed);
}

/// Hand the INT pin to the interrupt handler (falling edge).
pub fn install(io: &mut Io<'static>, mut int_pin: Input<'static>) {
    int_pin.listen(Event::FallingEdge);
    critical_section::with(|cs| {
        INT_PIN.borrow_ref_mut(cs).replace(int_pin);
    });
    io.set_interrupt_handler(on_touch_int);
}

/// Arm or disarm the INT pin as a light-sleep wake source (low level = a touch report is
/// pending). The pin shares its interrupt-type register between the falling-edge interrupt and
/// the wake-up, so the edge interrupt is switched off while armed and restored afterwards.
pub fn set_wakeup(enable: bool) {
    critical_section::with(|cs| {
        if let Some(pin) = INT_PIN.borrow_ref_mut(cs).as_mut() {
            if enable {
                pin.unlisten();
                let _ = pin.wakeup_enable(true, esp_hal::gpio::WakeEvent::LowLevel);
            } else {
                let _ = pin.wakeup_enable(false, esp_hal::gpio::WakeEvent::LowLevel);
                pin.clear_interrupt();
                pin.listen(Event::FallingEdge);
            }
        }
    });
}

/// Wait (at most 2 s) until INT has been high for 100 ms, so that going to sleep with a touch
/// still in progress does not wake up immediately. Returns whether INT is high.
pub fn wait_idle(delay: &esp_hal::delay::Delay) -> bool {
    let mut high_ms = 0;
    for _ in 0..2000 {
        if int_low() {
            high_ms = 0;
        } else {
            high_ms += 1;
            if high_ms >= 100 {
                return true;
            }
        }
        delay.delay_millis(1);
    }
    false
}

/// Number of INT falling edges since boot.
pub fn edges() -> u32 {
    EDGES.load(Ordering::Relaxed)
}

pub fn int_low() -> bool {
    critical_section::with(|cs| INT_PIN.borrow_ref(cs).as_ref().is_some_and(|p| p.is_low()))
}

/// True if INT fired (falling edge) since the last call. Reads are gated on edges only: reading
/// merely because INT is low makes the controller stretch the clock and freezes the I2C bus
/// (observed: firmware stuck in the read after a few touches).
pub fn pending(seen_edges: &mut u32) -> bool {
    let e = edges();
    let fired = e != *seen_edges;
    *seen_edges = e;
    fired
}

const DOT_RADIUS: i32 = 12;
/// No report for this long while touched = finger lifted.
const RELEASE_TIMEOUT_US: u64 = 120_000;

/// Paint test: dots follow the finger (one colour per quadrant), swipes show a bar at the
/// edge, a swipe up clears the canvas.
pub struct TouchTest {
    gestures: GestureDetector,
    active: bool,
    last_report_us: u64,
    /// Draw dots and swipe bars; off = gestures only (other demos own the screen).
    paint: bool,
    pub dots: u32,
}

impl TouchTest {
    pub fn new(disp: &mut Display) -> Self {
        draw_canvas(disp);
        Self { gestures: GestureDetector::new(), active: false, last_report_us: 0, paint: true, dots: 0 }
    }

    /// Gesture detection only, nothing is drawn.
    pub fn gestures_only() -> Self {
        Self { gestures: GestureDetector::new(), active: false, last_report_us: 0, paint: false, dots: 0 }
    }

    /// Feed one parsed report (`None` = not pressed). Returns a finished gesture, if any.
    pub fn handle(&mut self, disp: &mut Display, p: Option<Point>, now_us: u64) -> Option<Gesture> {
        if let Some(p) = p {
            self.active = true;
            self.last_report_us = now_us;
            self.dots += 1;
            if self.paint {
                dot(disp, p);
            }
        } else {
            self.active = false;
        }
        let g = self.gestures.update(p);
        g.inspect(|g| self.show(disp, *g))
    }

    /// Call regularly: ends a touch when the reports stop.
    pub fn tick(&mut self, disp: &mut Display, now_us: u64) -> Option<Gesture> {
        if self.active && now_us.saturating_sub(self.last_report_us) > RELEASE_TIMEOUT_US {
            self.active = false;
            let g = self.gestures.update(None);
            return g.inspect(|g| self.show(disp, *g));
        }
        None
    }

    fn show(&mut self, disp: &mut Display, g: Gesture) {
        if !self.paint {
            return;
        }
        let white = rgb565(255, 255, 255);
        let bar = match g {
            Gesture::Tap(_) => return,
            Gesture::SwipeLeft => Rect::new(30, 163, 14, 140),
            Gesture::SwipeRight => Rect::new(WIDTH as i32 - 44, 163, 14, 140),
            Gesture::SwipeUp => {
                draw_canvas(disp);
                let _ = disp.flush();
                return;
            }
            Gesture::SwipeDown => Rect::new(163, HEIGHT as i32 - 44, 140, 14),
        };
        disp.fill_rect(bar.x0, bar.y0, bar.x1 - bar.x0, bar.y1 - bar.y0, white);
        let _ = disp.flush_rect(bar);
    }
}

fn quadrant_color(p: Point) -> u16 {
    let (cx, cy) = (WIDTH / 2, HEIGHT / 2);
    match (p.x < cx, p.y < cy) {
        (true, true) => rgb565(255, 60, 60),   // top left: red
        (false, true) => rgb565(60, 255, 60),  // top right: green
        (true, false) => rgb565(80, 120, 255), // bottom left: blue
        (false, false) => rgb565(255, 255, 0), // bottom right: yellow
    }
}

fn dot(disp: &mut Display, p: Point) {
    let (x, y) = (p.x as i32, p.y as i32);
    disp.fill_disc(x, y, DOT_RADIUS, quadrant_color(p));
    let _ = disp.flush_rect(Rect::new(x - DOT_RADIUS, y - DOT_RADIUS, 2 * DOT_RADIUS + 1, 2 * DOT_RADIUS + 1));
}

/// Black canvas with the quadrant cross, the edge circle and the four quadrant centres.
fn draw_canvas(disp: &mut Display) {
    let (w, h) = (WIDTH as i32, HEIGHT as i32);
    disp.fill_rect(0, 0, w, h, rgb565(0, 0, 0));
    let grey = rgb565(90, 90, 90);
    disp.fill_rect(w / 2, 0, 1, h, grey);
    disp.fill_rect(0, h / 2, w, 1, grey);
    disp.circle_outline(w / 2, h / 2, w / 2 - 1, 3, rgb565(255, 255, 255));
    for (cx, cy) in [(w / 4, h / 4), (3 * w / 4, h / 4), (w / 4, 3 * h / 4), (3 * w / 4, 3 * h / 4)] {
        disp.fill_rect(cx - 8, cy, 17, 1, grey);
        disp.fill_rect(cx, cy - 8, 1, 17, grey);
    }
}
