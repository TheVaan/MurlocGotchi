//! Task 10: microSD card over SPI3 with a FAT file system (`embedded-sdmmc`).
//!
//! The socket is wired like an SDMMC slot (CLK 2, CMD 1, DAT0 3, DAT3/CS 41); esp-hal has no
//! SDMMC host, so the card is used in SPI mode: CLK = SCK, CMD = MOSI, DAT0 = MISO, DAT3 = CS.
//!
//! [`selftest`] runs once at boot: it identifies the card, writes, reads back and verifies a
//! small file, lists the root directory and measures sequential read speed (what sprite
//! streaming needs) at several SPI clocks.
use alloc::{format, string::String, vec, vec::Vec};
use core::ops::ControlFlow;
use embedded_hal::spi::SpiBus;
use embedded_hal_bus::spi::ExclusiveDevice;
use embedded_sdmmc::{sdcard::spi::AcquireOpts, Mode, SdCard, TimeSource, Timestamp, VolumeIdx, VolumeManager};
use esp_hal::{
    delay::Delay,
    gpio::{Level, Output, OutputConfig},
    peripherals::{GPIO1, GPIO2, GPIO3, GPIO41, SPI3},
    spi::{
        master::{Config, Spi},
        Mode as SpiMode,
    },
    time::{Instant, Rate},
};

/// Check a CRC16 on every block (protects the data, costs CPU time).
const SD_USE_CRC: bool = true;
/// SPI clock for the card initialisation (the specification demands at most 400 kHz).
const INIT_KHZ: u32 = 400;
/// Clock for the file system test and the benchmark file.
const WORK_MHZ: u32 = 20;
/// Read benchmark is repeated at these clocks to find the fastest one that still reads correctly.
const BENCH_MHZ: [u32; 4] = [10, 20, 26, 40];
/// Size of the benchmark file and of one read/write call.
const BENCH_BYTES: usize = 1024 * 1024;
const CHUNK: usize = 16 * 1024;
const TEST_NAME: &str = "MG_TEST.TXT";
const BENCH_NAME: &str = "MG_BENCH.BIN";

/// File time stamps come from a fixed value (the RTC time at boot).
struct FixedTime(Timestamp);

impl TimeSource for FixedTime {
    fn get_timestamp(&self) -> Timestamp {
        self.0
    }
}

fn dbg<E: core::fmt::Debug>(e: E) -> String {
    format!("{e:?}")
}

fn spi_config(khz: u32) -> Config {
    Config::default().with_frequency(Rate::from_khz(khz)).with_mode(SpiMode::_0)
}

/// Pattern used for the benchmark file; cheap to generate and to compare.
fn pattern(buf: &mut [u8]) {
    for (i, b) in buf.iter_mut().enumerate() {
        *b = (i as u32).wrapping_mul(31).wrapping_add(7) as u8;
    }
}

/// Run the whole test. Returns report lines for the status log; never panics on card problems.
pub fn selftest(
    spi3: SPI3<'static>,
    sck: GPIO2<'static>,
    mosi: GPIO1<'static>,
    miso: GPIO3<'static>,
    cs: GPIO41<'static>,
    time: Timestamp,
) -> Vec<String> {
    let mut out = Vec::new();
    if let Err(e) = run(&mut out, spi3, sck, mosi, miso, cs, time) {
        out.push(format!("FAILED: {e}"));
    }
    out
}

fn run(
    out: &mut Vec<String>,
    spi3: SPI3<'static>,
    sck: GPIO2<'static>,
    mosi: GPIO1<'static>,
    miso: GPIO3<'static>,
    cs: GPIO41<'static>,
    time: Timestamp,
) -> Result<(), String> {
    let mut spi = Spi::new(spi3, spi_config(INIT_KHZ))
        .map_err(dbg)?
        .with_sck(sck)
        .with_mosi(mosi)
        .with_miso(miso);
    let cs = Output::new(cs, Level::High, OutputConfig::default());
    // 74+ clock cycles with chip select high wake the card up for SPI mode.
    SpiBus::write(&mut spi, &[0xFF; 10]).map_err(dbg)?;
    SpiBus::flush(&mut spi).map_err(dbg)?;

    let device = ExclusiveDevice::new(spi, cs, Delay::new()).map_err(|_| "chip select")?;
    let options = AcquireOpts { use_crc: SD_USE_CRC, ..AcquireOpts::default() };
    let card = SdCard::new_with_options(device, Delay::new(), options);

    let t0 = Instant::now();
    let bytes = card.num_bytes().map_err(|e| format!("card init: {e:?} (card inserted?)"))?;
    out.push(format!(
        "card {:?}, {} MB, init {} ms",
        card.get_card_type(),
        bytes / 1_000_000,
        t0.elapsed().as_millis()
    ));

    card.spi(|d| d.bus_mut().apply_config(&spi_config(WORK_MHZ * 1000))).map_err(dbg)?;

    let manager = VolumeManager::new(card, FixedTime(time));
    // Re-clock the SPI bus through the volume manager, which owns the card from here on.
    let set_clock = |khz: u32| manager.device(|c| c.spi(|d| d.bus_mut().apply_config(&spi_config(khz))));
    let volume = manager.open_volume(VolumeIdx(0)).map_err(|e| format!("open volume: {e:?} (FAT formatted?)"))?;
    let root = volume.open_root_dir().map_err(dbg)?;

    // 1. Write, read back and compare a small file.
    let text = b"MurlocGotchi SD test file\r\nline 2: 0123456789 ABCDEF\r\n";
    let file = root.open_file_in_dir(TEST_NAME, Mode::ReadWriteCreateOrTruncate).map_err(dbg)?;
    file.write(text).map_err(dbg)?;
    file.close().map_err(dbg)?;
    let file = root.open_file_in_dir(TEST_NAME, Mode::ReadOnly).map_err(dbg)?;
    let mut back = [0u8; 128];
    let n = file.read(&mut back).map_err(dbg)?;
    file.close().map_err(dbg)?;
    let same = &back[..n] == text;
    out.push(format!("file {TEST_NAME}: wrote {} B, read {} B, content {}", text.len(), n, if same { "OK" } else { "DIFFERENT" }));

    // 2. List the root directory.
    let mut entries = Vec::new();
    root.iterate_dir(|e| {
        entries.push(format!("{} {}B", e.name, e.size));
        ControlFlow::Continue(())
    })
    .map_err(dbg)?;
    out.push(format!("root has {} entries: {}", entries.len(), entries.iter().take(8).map(String::as_str).collect::<Vec<_>>().join(", ")));

    // 3. Write the benchmark file (1 MiB).
    let mut wbuf = vec![0u8; CHUNK];
    pattern(&mut wbuf);
    let file = root.open_file_in_dir(BENCH_NAME, Mode::ReadWriteCreateOrTruncate).map_err(dbg)?;
    let t = Instant::now();
    for _ in 0..BENCH_BYTES / CHUNK {
        file.write(&wbuf).map_err(dbg)?;
    }
    file.close().map_err(dbg)?;
    let us = t.elapsed().as_micros().max(1);
    out.push(format!("write {} KB in {} ms = {} KB/s at {} MHz", BENCH_BYTES / 1000, us / 1000, BENCH_BYTES as u64 * 1000 / us, WORK_MHZ));

    // 4. Read it back at several clocks: speed and correctness.
    let mut rbuf = vec![0u8; CHUNK];
    for mhz in BENCH_MHZ {
        set_clock(mhz * 1000).map_err(dbg)?;
        let file = root.open_file_in_dir(BENCH_NAME, Mode::ReadOnly).map_err(dbg)?;
        let (mut total, mut read_us, mut bad) = (0usize, 0u64, false);
        let mut err = None;
        while !file.is_eof() {
            let t = Instant::now();
            match file.read(&mut rbuf) {
                Ok(n) => {
                    read_us += t.elapsed().as_micros();
                    bad |= rbuf[..n] != wbuf[..n];
                    total += n;
                }
                Err(e) => {
                    err = Some(format!("{e:?}"));
                    break;
                }
            }
        }
        let _ = file.close();
        match err {
            None => out.push(format!(
                "read {} KB at {} MHz: {} KB/s, data {}",
                total / 1000,
                mhz,
                total as u64 * 1000 / read_us.max(1),
                if bad || total != BENCH_BYTES { "WRONG" } else { "OK" }
            )),
            Some(e) => {
                out.push(format!("read at {mhz} MHz FAILED after {} KB: {e}", total / 1000));
                // The card may need a fresh start after an error; carry on at a safe clock.
                set_clock(WORK_MHZ * 1000).map_err(dbg)?;
            }
        }
    }

    // Leave the card tidy.
    set_clock(WORK_MHZ * 1000).map_err(dbg)?;
    root.delete_entry_in_dir(BENCH_NAME).map_err(dbg)?;
    out.push(format!("{BENCH_NAME} deleted, {TEST_NAME} kept"));
    Ok(())
}
