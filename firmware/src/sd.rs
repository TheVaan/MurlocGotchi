//! microSD card over SPI3 with a FAT file system (`embedded-sdmmc`).
//!
//! The socket is wired like an SDMMC slot (CLK 2, CMD 1, DAT0 3, DAT3/CS 41); esp-hal has no
//! SDMMC host, so the card is used in SPI mode: CLK = SCK, CMD = MOSI, DAT0 = MISO, DAT3 = CS.
//!
//! - [`selftest`] (task 10) identifies the card, writes, reads back and verifies a small file,
//!   lists the root directory and measures sequential read speed at several SPI clocks.
//! - [`open_anim`] / [`AnimSource`] (task 10b) keep the card open and serve a test animation
//!   file frame by frame, the way creature animations will be streamed.
use alloc::{format, string::String, vec, vec::Vec};
use core::ops::ControlFlow;
use embedded_hal::spi::SpiBus;
use embedded_hal_bus::spi::ExclusiveDevice;
use embedded_sdmmc::{
    sdcard::spi::AcquireOpts, Block, BlockDevice, BlockIdx, Mode, RawDirectory, RawFile, RawVolume, SdCard,
    TimeSource, Timestamp, VolumeIdx, VolumeManager,
};
use esp_hal::{
    delay::Delay,
    gpio::{Level, Output, OutputConfig},
    peripherals::{GPIO1, GPIO2, GPIO3, GPIO41, SPI3},
    spi::{
        master::{Config, Spi},
        Mode as SpiMode,
    },
    time::{Instant, Rate},
    Blocking,
};

/// Check a CRC16 on every block (protects the data, costs about 8 % read speed).
const SD_USE_CRC: bool = true;
/// SPI clock for the card initialisation (the specification demands at most 400 kHz).
const INIT_KHZ: u32 = 400;
/// Clock for normal operation (the card is spec'd for 25 MHz in default speed mode).
const WORK_MHZ: u32 = 20;
/// Read benchmark is repeated at these clocks to find the fastest one that still reads correctly.
const BENCH_MHZ: [u32; 4] = [10, 20, 26, 40];
/// Size of the benchmark file and of one read/write call.
const BENCH_BYTES: usize = 1024 * 1024;
const CHUNK: usize = 16 * 1024;
const TEST_NAME: &str = "MG_TEST.TXT";
const BENCH_NAME: &str = "MG_BENCH.BIN";

type Device = ExclusiveDevice<Spi<'static, Blocking>, Output<'static>, Delay>;
type Card = SdCard<Device, Delay>;
type Manager = VolumeManager<Card, FixedTime>;

/// File time stamps come from a fixed value (the RTC time at boot).
pub struct FixedTime(Timestamp);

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

/// Start the SPI bus, wake the card up and initialise it; leaves the bus at [`WORK_MHZ`].
fn open_card(
    out: &mut Vec<String>,
    spi3: SPI3<'static>,
    sck: GPIO2<'static>,
    mosi: GPIO1<'static>,
    miso: GPIO3<'static>,
    cs: GPIO41<'static>,
) -> Result<Card, String> {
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
    Ok(card)
}

/// Run the whole task 10 test. Returns report lines for the status log; never panics on card
/// problems.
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
    let card = open_card(out, spi3, sck, mosi, miso, cs)?;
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

// ---------------------------------------------------------------------------------------------
// Task 10b: test animation served from the card

/// Name of the test animation file.
pub const ANIM_NAME: &str = "MG_ANIM.BIN";
/// Frames in the test animation file and bytes per frame (31 KB = 62 sectors, the size the
/// render test gave for one RLE-compressed 240x240 frame).
pub const ANIM_FRAMES: u32 = 24;
pub const FRAME_BYTES: usize = 31 * 1024;
pub const ANIM_BYTES: usize = ANIM_FRAMES as usize * FRAME_BYTES;

/// Expected content of byte `i` of frame `frame` (a cheap deterministic pattern).
pub fn expected_byte(frame: u32, i: usize) -> u8 {
    (i as u32).wrapping_mul(31).wrapping_add(frame.wrapping_mul(17)).wrapping_add(7) as u8
}

/// True if `data` is exactly the pattern of frame `frame`.
pub fn frame_ok(frame: u32, data: &[u8]) -> bool {
    data.iter().enumerate().all(|(i, &b)| b == expected_byte(frame, i))
}

/// The card kept open, with the test animation file open for reading.
pub struct AnimSource {
    manager: Manager,
    volume: RawVolume,
    root: RawDirectory,
    file: Option<RawFile>,
}

/// Open the card and the test animation (creating the file on the card if it is missing).
/// On failure the report lines say why.
pub fn open_anim(
    spi3: SPI3<'static>,
    sck: GPIO2<'static>,
    mosi: GPIO1<'static>,
    miso: GPIO3<'static>,
    cs: GPIO41<'static>,
    time: Timestamp,
) -> Result<(AnimSource, Vec<String>), Vec<String>> {
    let mut out = Vec::new();
    match open_anim_inner(&mut out, spi3, sck, mosi, miso, cs, time) {
        Ok(src) => Ok((src, out)),
        Err(e) => {
            out.push(format!("FAILED: {e}"));
            Err(out)
        }
    }
}

fn open_anim_inner(
    out: &mut Vec<String>,
    spi3: SPI3<'static>,
    sck: GPIO2<'static>,
    mosi: GPIO1<'static>,
    miso: GPIO3<'static>,
    cs: GPIO41<'static>,
    time: Timestamp,
) -> Result<AnimSource, String> {
    let card = open_card(out, spi3, sck, mosi, miso, cs)?;
    let manager = VolumeManager::new(card, FixedTime(time));
    let volume = manager.open_raw_volume(VolumeIdx(0)).map_err(dbg)?;
    let root = manager.open_root_dir(volume).map_err(dbg)?;
    let mut src = AnimSource { manager, volume, root, file: None };
    src.ensure_file(out)?;
    src.file = Some(src.manager.open_file_in_dir(src.root, ANIM_NAME, Mode::ReadOnly).map_err(dbg)?);
    Ok(src)
}

impl AnimSource {
    /// Create the animation file if it is missing or has the wrong size.
    fn ensure_file(&mut self, out: &mut Vec<String>) -> Result<(), String> {
        if let Ok(entry) = self.manager.find_directory_entry(self.root, ANIM_NAME) {
            if entry.size as usize == ANIM_BYTES {
                out.push(format!("{ANIM_NAME}: {} frames x {} B present", ANIM_FRAMES, FRAME_BYTES));
                return Ok(());
            }
        }
        let t = Instant::now();
        let file = self
            .manager
            .open_file_in_dir(self.root, ANIM_NAME, Mode::ReadWriteCreateOrTruncate)
            .map_err(dbg)?;
        let mut buf = vec![0u8; FRAME_BYTES];
        for f in 0..ANIM_FRAMES {
            for (i, b) in buf.iter_mut().enumerate() {
                *b = expected_byte(f, i);
            }
            self.manager.write(file, &buf).map_err(dbg)?;
        }
        self.manager.close_file(file).map_err(dbg)?;
        out.push(format!(
            "{ANIM_NAME}: created, {} KB in {} ms",
            ANIM_BYTES / 1000,
            t.elapsed().as_millis()
        ));
        Ok(())
    }

    /// Read frame `idx` into `buf` (exactly [`FRAME_BYTES`] long) in pieces of `chunk` bytes and
    /// call `between` after each piece, so the caller can keep other work (audio) going during
    /// the long read.
    pub fn read_frame(
        &self,
        idx: u32,
        buf: &mut [u8],
        chunk: usize,
        between: &mut dyn FnMut(),
    ) -> Result<(), String> {
        let file = self.file.ok_or("no file")?;
        self.manager.file_seek_from_start(file, idx * FRAME_BYTES as u32).map_err(dbg)?;
        let mut done = 0;
        while done < buf.len() {
            let end = (done + chunk).min(buf.len());
            let n = self.manager.read(file, &mut buf[done..end]).map_err(dbg)?;
            if n == 0 {
                return Err("unexpected end of file".into());
            }
            done += n;
            between();
        }
        Ok(())
    }

    /// Read the whole animation into `dst` (preloading it into RAM).
    pub fn read_all(&self, dst: &mut [u8], chunk: usize, between: &mut dyn FnMut()) -> Result<(), String> {
        let file = self.file.ok_or("no file")?;
        self.manager.file_seek_from_start(file, 0).map_err(dbg)?;
        let mut done = 0;
        while done < dst.len() {
            let end = (done + chunk).min(dst.len());
            let n = self.manager.read(file, &mut dst[done..end]).map_err(dbg)?;
            if n == 0 {
                return Err("unexpected end of file".into());
            }
            done += n;
            between();
        }
        Ok(())
    }
}

impl Drop for AnimSource {
    fn drop(&mut self) {
        if let Some(f) = self.file.take() {
            let _ = self.manager.close_file(f);
        }
        let _ = self.manager.close_dir(self.root);
        let _ = self.manager.close_volume(self.volume);
    }
}

/// The card kept open for reading asset files by path, e.g. `bg/a0d.mgi` (one directory level,
/// FAT 8.3 names, see docs/planung/07). Used through `murlocgotchi_ui::CachedAssets`.
pub struct SdFiles {
    manager: Manager,
    root: RawDirectory,
    /// Files read completely so far, their bytes and the time the reads took.
    pub files_read: u32,
    pub bytes_read: u64,
    pub read_us: u64,
    /// Reads that failed for another reason than "file not found".
    pub failures: u32,
}

/// What the start of the card found.
pub enum CardStart {
    /// A card with a FAT volume, ready for files.
    Ready(SdFiles),
    /// A card that answers but has no FAT volume in its first partition (new from the shop, exFAT,
    /// wiped): the player may have it formatted.
    Unformatted(UnformattedCard),
    /// No card, or one that does not answer. The game runs with its stand-ins.
    Missing,
}

/// Open the card for assets; the report lines say what was found.
pub fn open_assets(
    spi3: SPI3<'static>,
    sck: GPIO2<'static>,
    mosi: GPIO1<'static>,
    miso: GPIO3<'static>,
    cs: GPIO41<'static>,
    time: Timestamp,
) -> (CardStart, Vec<String>) {
    let mut out = Vec::new();
    let card = match open_card(&mut out, spi3, sck, mosi, miso, cs) {
        Ok(card) => card,
        Err(e) => {
            out.push(format!("no usable card: {e}"));
            return (CardStart::Missing, out);
        }
    };
    let manager = VolumeManager::new(card, FixedTime(time));
    match manager.open_raw_volume(VolumeIdx(0)) {
        Ok(volume) => match manager.open_root_dir(volume) {
            Ok(root) => (CardStart::Ready(SdFiles { manager, root, files_read: 0, bytes_read: 0, read_us: 0, failures: 0 }), out),
            Err(e) => {
                out.push(format!("no usable card: {}", dbg(e)));
                (CardStart::Missing, out)
            }
        },
        // the card answers but has no (readable) FAT volume: only this may be formatted
        Err(embedded_sdmmc::Error::FormatError(why)) => {
            out.push(format!("card has no usable file system: {why}"));
            let (card, _) = manager.free();
            (CardStart::Unformatted(UnformattedCard { card, time }), out)
        }
        Err(e) => {
            out.push(format!("no usable card: {}", dbg(e)));
            (CardStart::Missing, out)
        }
    }
}

/// Why a format did not work.
pub enum FormatFailure {
    /// Under 64 MB there is no FAT32.
    TooSmall,
    /// The card refused a write or does not tell its size.
    Card(String),
}

/// A card that answers but has no usable file system.
pub struct UnformattedCard {
    card: Card,
    time: Timestamp,
}

/// The card's sectors for the formatter.
struct CardSectors<'a>(&'a Card);

impl murlocgotchi_fatfmt::SectorWriter for CardSectors<'_> {
    type Error = <Card as BlockDevice>::Error;

    fn write(&mut self, first: u32, data: &[u8]) -> Result<(), Self::Error> {
        let blocks: Vec<Block> = data
            .chunks(Block::LEN)
            .map(|c| {
                let mut b = Block::new();
                b.contents.copy_from_slice(c);
                b
            })
            .collect();
        BlockDevice::write(self.0, &blocks, BlockIdx(first))
    }
}

impl UnformattedCard {
    /// The size of the card in MB (0 if it does not say).
    pub fn megabytes(&self) -> u32 {
        self.card.num_bytes().map_or(0, |b| (b / 1_000_000) as u32)
    }

    /// Write an MBR and an empty FAT32 volume; `progress(done, total)` follows every write. On
    /// success the card is open for files, empty.
    pub fn format(self, volume_id: u32, progress: &mut dyn FnMut(u32, u32)) -> Result<SdFiles, FormatFailure> {
        let sectors = self.card.num_bytes().map_err(|e| FormatFailure::Card(format!("size: {e:?}")))? / Block::LEN as u64;
        let sectors = sectors.min(u64::from(u32::MAX)) as u32;
        murlocgotchi_fatfmt::format(&mut CardSectors(&self.card), sectors, volume_id, progress).map_err(|e| match e {
            murlocgotchi_fatfmt::Error::TooSmall | murlocgotchi_fatfmt::Error::TooBig => FormatFailure::TooSmall,
            murlocgotchi_fatfmt::Error::Device(e) => FormatFailure::Card(format!("write: {e:?}")),
        })?;
        // mount what was written, the way every start does
        let manager = VolumeManager::new(self.card, FixedTime(self.time));
        let volume = manager.open_raw_volume(VolumeIdx(0)).map_err(|e| FormatFailure::Card(format!("mount: {e:?}")))?;
        let root = manager.open_root_dir(volume).map_err(|e| FormatFailure::Card(format!("root: {e:?}")))?;
        Ok(SdFiles { manager, root, files_read: 0, bytes_read: 0, read_us: 0, failures: 0 })
    }
}

impl SdFiles {
    fn read_file(&mut self, path: &str, progress: &mut dyn FnMut()) -> Result<Vec<u8>, String> {
        let (dir_name, file_name) = match path.split_once('/') {
            Some((d, f)) => (Some(d), f),
            None => (None, path),
        };
        let dir = match dir_name {
            Some(d) => self.manager.open_dir(self.root, d).map_err(dbg)?,
            None => self.root,
        };
        let result = self.read_in(dir, file_name, progress);
        if dir_name.is_some() {
            let _ = self.manager.close_dir(dir);
        }
        result
    }

    fn read_in(&self, dir: RawDirectory, name: &str, progress: &mut dyn FnMut()) -> Result<Vec<u8>, String> {
        let file = self.manager.open_file_in_dir(dir, name, Mode::ReadOnly).map_err(dbg)?;
        let result = (|| {
            let len = self.manager.file_length(file).map_err(dbg)? as usize;
            let mut buf = vec![0u8; len];
            let mut done = 0;
            while done < len {
                let end = (done + CHUNK).min(len);
                let n = self.manager.read(file, &mut buf[done..end]).map_err(dbg)?;
                if n == 0 {
                    return Err(String::from("unexpected end of file"));
                }
                done += n;
                progress();
            }
            Ok(buf)
        })();
        let _ = self.manager.close_file(file);
        result
    }
}

impl murlocgotchi_ui::FileSource for SdFiles {
    fn load(&mut self, path: &str) -> Option<Vec<u8>> {
        self.load_with(path, &mut || {})
    }

    /// Looks the file up in its directory without reading it.
    fn exists(&mut self, path: &str) -> bool {
        let (dir_name, file_name) = match path.split_once('/') {
            Some((d, f)) => (Some(d), f),
            None => (None, path),
        };
        let dir = match dir_name {
            Some(d) => match self.manager.open_dir(self.root, d) {
                Ok(dir) => dir,
                Err(_) => return false,
            },
            None => self.root,
        };
        let there = match self.manager.open_file_in_dir(dir, file_name, Mode::ReadOnly) {
            Ok(file) => {
                let _ = self.manager.close_file(file);
                true
            }
            Err(_) => false,
        };
        if dir_name.is_some() {
            let _ = self.manager.close_dir(dir);
        }
        there
    }

    /// Reads in pieces of 16 KB and calls `progress` after each (the time for it is counted in
    /// `read_us` too, so the numbers include what the caller does there).
    fn load_with(&mut self, path: &str, progress: &mut dyn FnMut()) -> Option<Vec<u8>> {
        let t = Instant::now();
        let result = self.read_file(path, progress);
        self.read_us += t.elapsed().as_micros();
        match result {
            Ok(bytes) => {
                self.files_read += 1;
                self.bytes_read += bytes.len() as u64;
                Some(bytes)
            }
            Err(e) => {
                if !e.contains("NotFound") {
                    self.failures += 1;
                }
                None
            }
        }
    }
}

/// A file on the card open for writing (see [`SdFiles::create`]).
pub struct SdWriter {
    file: RawFile,
    dir: RawDirectory,
}

impl SdFiles {
    /// The folder `name` in the root, made if it is missing.
    fn folder(&mut self, name: &str) -> Result<RawDirectory, String> {
        match self.manager.open_dir(self.root, name) {
            Ok(d) => Ok(d),
            Err(embedded_sdmmc::Error::NotFound) => {
                self.manager.make_dir_in_dir(self.root, name).map_err(dbg)?;
                self.manager.open_dir(self.root, name).map_err(dbg)
            }
            Err(e) => Err(dbg(e)),
        }
    }

    /// Start a file `folder/name.ext` (an existing one is replaced). The path must have passed
    /// `murlocgotchi_transfer::valid_path`.
    pub fn create(&mut self, path: &str) -> Result<SdWriter, String> {
        let (folder, name) = path.split_once('/').ok_or_else(|| String::from("bad path"))?;
        let dir = self.folder(folder)?;
        match self.manager.open_file_in_dir(dir, name, Mode::ReadWriteCreateOrTruncate) {
            Ok(file) => Ok(SdWriter { file, dir }),
            Err(e) => {
                let _ = self.manager.close_dir(dir);
                Err(dbg(e))
            }
        }
    }

    pub fn write(&self, w: &SdWriter, data: &[u8]) -> Result<(), String> {
        self.manager.write(w.file, data).map_err(dbg)
    }

    /// Close the file (this also writes the directory entry).
    pub fn finish(&self, w: SdWriter) -> Result<(), String> {
        let closed = self.manager.close_file(w.file).map_err(dbg);
        let _ = self.manager.close_dir(w.dir);
        closed
    }

    /// Close and delete the file of a failed transfer (best effort).
    pub fn discard(&mut self, w: SdWriter, path: &str) {
        let _ = self.manager.close_file(w.file);
        if let Some((_, name)) = path.split_once('/') {
            let _ = self.manager.delete_entry_in_dir(w.dir, name);
        }
        let _ = self.manager.close_dir(w.dir);
    }

    /// Delete a finished file (best effort).
    pub fn delete(&mut self, path: &str) {
        if let Some((folder, name)) = path.split_once('/') {
            if let Ok(dir) = self.manager.open_dir(self.root, folder) {
                let _ = self.manager.delete_entry_in_dir(dir, name);
                let _ = self.manager.close_dir(dir);
            }
        }
    }

    /// Read a file back from the card and return its CRC-32 and size (the check after writing).
    pub fn crc_of(&mut self, path: &str) -> Result<(u32, u32), String> {
        let (folder, name) = path.split_once('/').ok_or_else(|| String::from("bad path"))?;
        let dir = self.manager.open_dir(self.root, folder).map_err(dbg)?;
        let result = (|| {
            let file = self.manager.open_file_in_dir(dir, name, Mode::ReadOnly).map_err(dbg)?;
            let outcome = (|| {
                let mut buf = vec![0u8; CHUNK];
                let (mut crc, mut total) = (0u32, 0u32);
                loop {
                    let n = self.manager.read(file, &mut buf).map_err(dbg)?;
                    if n == 0 {
                        break;
                    }
                    crc = murlocgotchi_transfer::crc32_update(crc, &buf[..n]);
                    total += n as u32;
                }
                Ok((crc, total))
            })();
            let _ = self.manager.close_file(file);
            outcome
        })();
        let _ = self.manager.close_dir(dir);
        result
    }
}
