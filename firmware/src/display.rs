//! CO5300 AMOLED over half-duplex QSPI (SPI2 + GDMA), full-frame RGB565 framebuffer in PSRAM.
//!
//! Wire format (Arduino_GFX / esp_lcd style): every transaction is `opcode(8) addr(24) data`
//! with opcode and address on one line. Commands use opcode 0x02 and data on one line;
//! pixels use opcode 0x32 and data on four lines. The address carries the panel command in
//! its middle byte (`00 cmd 00`): 0x2C starts a RAM write, 0x3C continues it after a chunk.
//!
//! The framebuffer stores big-endian RGB565 (high byte first) so the DMA can read it
//! straight from PSRAM; use [`rgb565`] to build pixel values.
use alloc::vec::Vec;
use core::ptr::addr_of_mut;
use esp_hal::{
    delay::Delay,
    dma::{DmaDescriptor, DmaTxBuf},
    gpio::Output,
    spi::master::{Address, Command, DataMode, SpiDma},
    Blocking,
};
use murlocgotchi_hw_drivers::co5300::{
    self, window_params, CMD_CASET, CMD_RAMWR, CMD_RASET, COL_OFFSET, HEIGHT, INIT_SEQUENCE,
    ROW_OFFSET, WIDTH,
};

/// Largest payload of one SPI DMA transfer in esp-hal (`MAX_DMA_SIZE`).
const MAX_CHUNK: usize = 32736;
/// Descriptors cover 4095 bytes each (PSRAM source needs no extra alignment on the S3).
const PIX_DESCRIPTORS: usize = MAX_CHUNK.div_ceil(4095) + 1;

static mut PIX_DESC: [DmaDescriptor; PIX_DESCRIPTORS] = [DmaDescriptor::EMPTY; PIX_DESCRIPTORS];
static mut CMD_DESC: [DmaDescriptor; 1] = [DmaDescriptor::EMPTY; 1];
static mut CMD_BUF: [u8; 64] = [0; 64];
/// Pixel data is copied here (internal RAM) before it is sent, so the DMA never reads the PSRAM:
/// a DMA read from the PSRAM now and then stalled while the CPU used the PSRAM or the flash
/// cache, and the data stream of the first block of a flush broke up (random coloured band at
/// the top of the panel).
static mut PIX_BOUNCE: [u8; MAX_CHUNK] = [0; MAX_CHUNK];

pub const PIXELS: usize = WIDTH as usize * HEIGHT as usize;

/// RGB888 -> big-endian RGB565 as stored in the framebuffer.
pub const fn rgb565(r: u8, g: u8, b: u8) -> u16 {
    let v = ((r as u16 & 0xF8) << 8) | ((g as u16 & 0xFC) << 3) | (b as u16 >> 3);
    v.swap_bytes()
}

/// Half-open pixel rectangle `x0..x1`, `y0..y1`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x0: x, y0: y, x1: x + w, y1: y + h }
    }

    pub fn union(self, o: Rect) -> Rect {
        Rect {
            x0: self.x0.min(o.x0),
            y0: self.y0.min(o.y0),
            x1: self.x1.max(o.x1),
            y1: self.y1.max(o.y1),
        }
    }

    /// Part of the rectangle on the screen, `None` if nothing is left.
    pub fn clipped(self) -> Option<Rect> {
        let r = Rect {
            x0: self.x0.max(0),
            y0: self.y0.max(0),
            x1: self.x1.min(WIDTH as i32),
            y1: self.y1.min(HEIGHT as i32),
        };
        (r.x0 < r.x1 && r.y0 < r.y1).then_some(r)
    }

    /// Widen to an even start and an even (exclusive) end, i.e. an odd inclusive end.
    fn aligned(self) -> Rect {
        Rect { x0: self.x0 & !1, y0: self.y0 & !1, x1: (self.x1 + 1) & !1, y1: (self.y1 + 1) & !1 }
    }
}

pub struct Display {
    spi: Option<SpiDma<'static, Blocking>>,
    cmd_buf: Option<DmaTxBuf>,
    pix_desc: Option<&'static mut [DmaDescriptor]>,
    rst: Output<'static>,
    fb: &'static mut [u16],
}

impl Display {
    /// Takes the configured SPI+DMA bus, the reset pin and a zeroed framebuffer.
    pub fn new(spi: SpiDma<'static, Blocking>, rst: Output<'static>, fb: Vec<u16>) -> Self {
        assert_eq!(fb.len(), PIXELS);
        let cmd_buf = unsafe {
            DmaTxBuf::new(&mut *addr_of_mut!(CMD_DESC), &mut *addr_of_mut!(CMD_BUF))
                .expect("command DMA buffer")
        };
        Self {
            spi: Some(spi),
            cmd_buf: Some(cmd_buf),
            pix_desc: Some(unsafe { &mut *addr_of_mut!(PIX_DESC) }),
            rst,
            fb: fb.leak(),
        }
    }

    /// Hardware reset plus the CO5300 init sequence. The BLDO1 rail must already be on.
    pub fn init(&mut self, delay: &Delay) -> Result<(), &'static str> {
        self.rst.set_high();
        delay.delay_millis(10);
        self.rst.set_low();
        delay.delay_millis(20);
        self.rst.set_high();
        delay.delay_millis(120);
        for step in INIT_SEQUENCE {
            self.write_cmd(step.cmd, step.params)?;
            if step.delay_ms > 0 {
                delay.delay_millis(step.delay_ms as u32);
            }
        }
        Ok(())
    }

    /// Send one panel command with its parameters (single-line QSPI write).
    pub fn write_cmd(&mut self, cmd: u8, params: &[u8]) -> Result<(), &'static str> {
        let spi = self.spi.take().ok_or("spi missing")?;
        let mut buf = self.cmd_buf.take().ok_or("cmd buf missing")?;
        buf.fill(params);
        let transfer = match spi.half_duplex_write(
            DataMode::Single,
            Command::_8Bit(0x02, DataMode::Single),
            Address::_24Bit((cmd as u32) << 8, DataMode::Single),
            0,
            params.len(),
            buf,
        ) {
            Ok(t) => t,
            Err((_e, spi, buf)) => {
                self.spi = Some(spi);
                self.cmd_buf = Some(buf);
                return Err("cmd transfer start failed");
            }
        };
        let (spi, buf) = transfer.wait();
        self.spi = Some(spi);
        self.cmd_buf = Some(buf);
        Ok(())
    }

    pub fn set_brightness(&mut self, level: u8) -> Result<(), &'static str> {
        self.write_cmd(co5300::CMD_BRIGHTNESS, &co5300::brightness_params(level))
    }

    pub fn display_on(&mut self, on: bool) -> Result<(), &'static str> {
        self.write_cmd(
            if on { co5300::CMD_DISPLAY_ON } else { co5300::CMD_DISPLAY_OFF },
            &[],
        )
    }

    fn set_window(&mut self, x0: u16, x1: u16, y0: u16, y1: u16) -> Result<(), &'static str> {
        self.write_cmd(CMD_CASET, &window_params(x0, x1, COL_OFFSET))?;
        self.write_cmd(CMD_RASET, &window_params(y0, y1, ROW_OFFSET))
    }

    /// Send `len` bytes of the framebuffer starting at byte offset `off` as pixel data
    /// (blocking, DMA from an internal-RAM bounce buffer, split into esp-hal-sized transfers). `first`
    /// selects RAMWR (0x2C) for the very first transfer after a window change and the
    /// continue command (0x3C) afterwards.
    fn send_pixels(&mut self, off: usize, len: usize, first: &mut bool) -> Result<(), &'static str> {
        let base = self.fb.as_mut_ptr() as *mut u8;
        let mut done = 0;
        while done < len {
            let n = (len - done).min(MAX_CHUNK);
            // SAFETY: the framebuffer is leaked ('static); callers keep `off + len` within it.
            // The bounce buffer is only used here, one transfer at a time, and the DMA is
            // finished (`wait()` below) before it is written again.
            let chunk = unsafe {
                let bounce = core::slice::from_raw_parts_mut(addr_of_mut!(PIX_BOUNCE) as *mut u8, n);
                bounce.copy_from_slice(core::slice::from_raw_parts(base.add(off + done), n));
                bounce
            };
            let desc = self.pix_desc.take().ok_or("pix desc missing")?;
            let buf = DmaTxBuf::new(desc, chunk).map_err(|_| "pixel dma buffer")?;
            let ram_cmd = if *first { CMD_RAMWR } else { 0x3C };
            let spi = self.spi.take().ok_or("spi missing")?;
            let transfer = match spi.half_duplex_write(
                DataMode::Quad,
                Command::_8Bit(0x32, DataMode::Single),
                Address::_24Bit((ram_cmd as u32) << 8, DataMode::Single),
                0,
                n,
                buf,
            ) {
                Ok(t) => t,
                Err((_e, spi, buf)) => {
                    self.spi = Some(spi);
                    self.pix_desc = Some(buf.split().0);
                    return Err("pixel transfer start failed");
                }
            };
            let (spi, buf) = transfer.wait();
            self.spi = Some(spi);
            self.pix_desc = Some(buf.split().0);
            *first = false;
            done += n;
        }
        Ok(())
    }

    /// Push the whole framebuffer to the panel.
    pub fn flush(&mut self) -> Result<(), &'static str> {
        self.set_window(0, WIDTH - 1, 0, HEIGHT - 1)?;
        self.send_pixels(0, PIXELS * 2, &mut true)
    }

    /// Push only `rect` (clipped to the screen). The panel wants an even start and an odd
    /// end coordinate, so the rectangle is widened accordingly. Full-width rectangles are one
    /// contiguous block of the framebuffer; narrower ones go out row by row.
    pub fn flush_rect(&mut self, rect: Rect) -> Result<(), &'static str> {
        let Some(r) = rect.clipped().map(Rect::aligned) else {
            return Ok(());
        };
        self.set_window(r.x0 as u16, r.x1 as u16 - 1, r.y0 as u16, r.y1 as u16 - 1)?;
        let stride = WIDTH as usize * 2;
        let row_bytes = (r.x1 - r.x0) as usize * 2;
        let mut first = true;
        if row_bytes == stride {
            let off = r.y0 as usize * stride;
            return self.send_pixels(off, (r.y1 - r.y0) as usize * stride, &mut first);
        }
        for y in r.y0..r.y1 {
            self.send_pixels(y as usize * stride + r.x0 as usize * 2, row_bytes, &mut first)?;
        }
        Ok(())
    }

    pub fn fb(&mut self) -> &mut [u16] {
        self.fb
    }

    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: u16) {
        let (w_max, h_max) = (WIDTH as i32, HEIGHT as i32);
        for yy in y.max(0)..(y + h).min(h_max) {
            let row = yy as usize * WIDTH as usize;
            for xx in x.max(0)..(x + w).min(w_max) {
                self.fb[row + xx as usize] = color;
            }
        }
    }

    /// Filled disc (clipped to the screen).
    pub fn fill_disc(&mut self, cx: i32, cy: i32, r: i32, color: u16) {
        for y in (cy - r).max(0)..=(cy + r).min(HEIGHT as i32 - 1) {
            for x in (cx - r).max(0)..=(cx + r).min(WIDTH as i32 - 1) {
                if (x - cx) * (x - cx) + (y - cy) * (y - cy) <= r * r {
                    self.fb[y as usize * WIDTH as usize + x as usize] = color;
                }
            }
        }
    }

    /// Circle outline of the given outer radius and thickness (pixels).
    pub fn circle_outline(&mut self, cx: i32, cy: i32, r: i32, thickness: i32, color: u16) {
        let (outer, inner) = (r * r, (r - thickness) * (r - thickness));
        for y in (cy - r).max(0)..=(cy + r).min(HEIGHT as i32 - 1) {
            for x in (cx - r).max(0)..=(cx + r).min(WIDTH as i32 - 1) {
                let d = (x - cx) * (x - cx) + (y - cy) * (y - cy);
                if d <= outer && d >= inner {
                    self.fb[y as usize * WIDTH as usize + x as usize] = color;
                }
            }
        }
    }
}
