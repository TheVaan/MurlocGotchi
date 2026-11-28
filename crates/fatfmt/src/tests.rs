use super::*;
use embedded_sdmmc::{Block, BlockCount, BlockDevice, BlockIdx, Mode, TimeSource, Timestamp, VolumeIdx, VolumeManager};
use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;

#[derive(Debug, PartialEq, Eq)]
struct Refused;

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the card refused")
    }
}

impl core::error::Error for Refused {}

/// A card of `total` sectors that holds garbage (0xE5) until something is written to it.
struct Mem {
    total: u32,
    blocks: RefCell<HashMap<u32, [u8; SECTOR]>>,
    /// `write` calls so far, and the call that fails (counted from 1; 0 = none does).
    calls: u32,
    fail_at: u32,
}

impl Mem {
    fn new(total: u32) -> Self {
        Mem { total, blocks: RefCell::new(HashMap::new()), calls: 0, fail_at: 0 }
    }

    fn sector(&self, i: u32) -> [u8; SECTOR] {
        self.blocks.borrow().get(&i).copied().unwrap_or([0xE5; SECTOR])
    }
}

impl SectorWriter for Mem {
    type Error = Refused;

    fn write(&mut self, first: u32, data: &[u8]) -> Result<(), Refused> {
        self.calls += 1;
        if self.calls == self.fail_at {
            return Err(Refused);
        }
        assert_eq!(data.len() % SECTOR, 0);
        let n = (data.len() / SECTOR) as u32;
        assert!(first + n <= self.total, "writes past the end of the card");
        let mut blocks = self.blocks.borrow_mut();
        for i in 0..n {
            let mut s = [0u8; SECTOR];
            s.copy_from_slice(&data[i as usize * SECTOR..(i as usize + 1) * SECTOR]);
            blocks.insert(first + i, s);
        }
        Ok(())
    }
}

impl BlockDevice for Mem {
    type Error = Refused;

    fn read(&self, blocks: &mut [Block], start: BlockIdx) -> Result<(), Refused> {
        for (i, b) in blocks.iter_mut().enumerate() {
            b.contents = self.sector(start.0 + i as u32);
        }
        Ok(())
    }

    fn write(&self, blocks: &[Block], start: BlockIdx) -> Result<(), Refused> {
        let mut map = self.blocks.borrow_mut();
        for (i, b) in blocks.iter().enumerate() {
            map.insert(start.0 + i as u32, b.contents);
        }
        Ok(())
    }

    fn num_blocks(&self) -> Result<BlockCount, Refused> {
        Ok(BlockCount(self.total))
    }
}

struct Clock;

impl TimeSource for Clock {
    fn get_timestamp(&self) -> Timestamp {
        Timestamp::from_calendar(2027, 1, 15, 12, 0, 0).unwrap()
    }
}

const MB: u64 = 1_000_000;
const GB: u64 = 1_000_000_000;

fn sectors(bytes: u64) -> u32 {
    (bytes / SECTOR as u64) as u32
}

fn formatted(total: u32) -> Mem {
    let mut m = Mem::new(total);
    format(&mut m, total, 0x1234_5678, &mut |_, _| {}).expect("formats");
    m
}

#[test]
fn the_layout_fits_cards_from_64_mb_to_128_gb() {
    for bytes in [64 * MB, 100 * MB, 500 * MB, GB, 2 * GB, 4 * GB, 8 * GB, 16 * GB, 32 * GB, 64 * GB, 128 * GB] {
        let l = Layout::for_card::<()>(sectors(bytes)).unwrap_or_else(|e| panic!("{bytes}: {e:?}"));
        assert!(l.sectors_per_cluster.is_power_of_two() && l.sectors_per_cluster <= 64, "{bytes}: {l:?}");
        assert!(l.clusters >= MIN_CLUSTERS, "{bytes}: {l:?}");
        // the FAT has an entry for every cluster (and the two first ones)
        assert!(u64::from(l.fat_sectors) * 128 >= u64::from(l.clusters) + 2, "{bytes}: {l:?}");
        // everything lies inside the partition and the partition inside the card
        assert!(u64::from(l.data_start()) + u64::from(l.clusters) * u64::from(l.sectors_per_cluster) <= u64::from(l.total_sectors), "{bytes}: {l:?}");
        // up to 8 GB the cluster count is kept at the wanted size (a short format)
        if bytes <= 8 * GB {
            assert!(l.clusters <= WANTED_CLUSTERS, "{bytes}: {l:?}");
        }
        // what files can use is nearly the whole card (the 4 MiB before the partition aside)
        assert!(l.capacity_bytes() + 5 * 1_048_576 >= bytes * 99 / 100, "{bytes}: {l:?}");
    }
}

#[test]
fn a_card_that_is_too_small_is_refused() {
    for bytes in [0, MB, 16 * MB, 30 * MB] {
        assert_eq!(Layout::for_card::<()>(sectors(bytes)), Err(Error::TooSmall), "{bytes}");
    }
    let mut m = Mem::new(sectors(10 * MB));
    assert_eq!(format(&mut m, sectors(10 * MB), 1, &mut |_, _| {}), Err(Error::TooSmall));
    assert_eq!(m.calls, 0, "a refused card is not touched");
}

#[test]
fn the_formatted_card_mounts_and_files_go_in_and_come_out() {
    let m = formatted(sectors(256 * MB));
    let manager = VolumeManager::new(m, Clock);
    let volume = manager.open_volume(VolumeIdx(0)).expect("the volume opens");
    let root = volume.open_root_dir().expect("the root opens");

    // the layout of the game's card: a folder with files
    root.make_dir_in_dir("BG").expect("make a folder");
    let dir = root.open_dir("BG").expect("open it");
    let data: Vec<u8> = (0..300_000u32).map(|i| (i * 31 + 7) as u8).collect();
    let file = dir.open_file_in_dir("A0D.MGI", Mode::ReadWriteCreateOrTruncate).unwrap();
    file.write(&data).unwrap();
    file.close().unwrap();
    let file = dir.open_file_in_dir("A0D.MGI", Mode::ReadOnly).unwrap();
    let mut back = vec![0u8; data.len() + 10];
    let mut got = 0;
    while got < data.len() {
        let n = file.read(&mut back[got..]).unwrap();
        assert!(n > 0, "the file ends early at {got}");
        got += n;
    }
    assert_eq!(&back[..data.len()], &data[..]);
    assert!(file.is_eof());
    file.close().unwrap();

    // a file in the root, and what the root lists
    let file = root.open_file_in_dir("SAVE.TXT", Mode::ReadWriteCreateOrTruncate).unwrap();
    file.write(b"hello").unwrap();
    file.close().unwrap();
    let mut names = Vec::new();
    root.iterate_dir(|e| {
        names.push(e.name.to_string());
        core::ops::ControlFlow::Continue(())
    })
    .unwrap();
    names.sort();
    assert_eq!(names, ["BG", "SAVE.TXT"]);
}

#[test]
fn what_was_on_the_card_before_is_gone() {
    // the card is full of garbage (0xE5 everywhere): the root directory must not show any of it
    let m = formatted(sectors(128 * MB));
    let manager = VolumeManager::new(m, Clock);
    let volume = manager.open_volume(VolumeIdx(0)).unwrap();
    let root = volume.open_root_dir().unwrap();
    let mut count = 0;
    root.iterate_dir(|_| {
        count += 1;
        core::ops::ControlFlow::Continue(())
    })
    .unwrap();
    assert_eq!(count, 0);
}

#[test]
fn the_boot_sector_says_what_the_layout_says() {
    let total = sectors(GB);
    let m = formatted(total);
    let l = Layout::for_card::<()>(total).unwrap();
    let boot = m.sector(PARTITION_START);
    let backup = m.sector(PARTITION_START + 6);
    assert_eq!(boot, backup, "the backup boot sector is a copy");
    assert_eq!(m.sector(PARTITION_START + 1), m.sector(PARTITION_START + 7), "the FSInfo copy");
    assert_eq!(u16::from_le_bytes([boot[11], boot[12]]), 512);
    assert_eq!(u32::from(boot[13]), l.sectors_per_cluster);
    assert_eq!(u32::from_le_bytes(boot[32..36].try_into().unwrap()), l.partition_sectors);
    assert_eq!(u32::from_le_bytes(boot[36..40].try_into().unwrap()), l.fat_sectors);
    assert_eq!(&boot[82..90], b"FAT32   ");
    assert_eq!(&boot[510..512], &[0x55, 0xAA]);
    // the MBR points at the partition
    let mbr = m.sector(0);
    assert_eq!(&mbr[510..512], &[0x55, 0xAA]);
    assert_eq!(mbr[450], 0x0C);
    assert_eq!(u32::from_le_bytes(mbr[454..458].try_into().unwrap()), PARTITION_START);
    assert_eq!(u32::from_le_bytes(mbr[458..462].try_into().unwrap()), l.partition_sectors);
    // both FATs start with the media byte and the root directory's end mark, and are empty after
    for fat in 0..2 {
        let s = m.sector(l.fat_start(fat));
        assert_eq!(u32::from_le_bytes(s[0..4].try_into().unwrap()), 0x0FFF_FFF8);
        assert_eq!(u32::from_le_bytes(s[8..12].try_into().unwrap()), 0x0FFF_FFFF);
        assert!(s[12..].iter().all(|b| *b == 0));
        assert!(m.sector(l.fat_start(fat) + l.fat_sectors - 1).iter().all(|b| *b == 0));
    }
}

#[test]
fn a_format_that_stops_anywhere_leaves_an_unformatted_card_not_a_broken_one() {
    let total = sectors(128 * MB);
    let mut clean = Mem::new(total);
    format(&mut clean, total, 1, &mut |_, _| {}).unwrap();
    let writes = clean.calls;
    assert!(writes > 5);
    for stop in 1..=writes {
        let mut m = Mem::new(total);
        m.fail_at = stop;
        let result = format(&mut m, total, 1, &mut |_, _| {});
        assert_eq!(result, Err(Error::Device(Refused)), "stop at write {stop}");
        let mbr = m.sector(0);
        assert_ne!(&mbr[510..512], &[0x55, 0xAA], "stop at write {stop}: the card still looks formatted");
    }
}

#[test]
fn the_progress_counts_up_to_the_total() {
    let total = sectors(512 * MB);
    let mut m = Mem::new(total);
    let mut seen = Vec::new();
    let l = format(&mut m, total, 1, &mut |done, all| seen.push((done, all))).unwrap();
    assert!(seen.windows(2).all(|w| w[0].0 < w[1].0), "{seen:?}");
    assert!(seen.iter().all(|(_, all)| *all == l.sectors_to_write()));
    assert_eq!(seen.last(), Some(&(l.sectors_to_write(), l.sectors_to_write())));
}

/// The partition only, written into a file at offset 0 (what `fsck.fat` wants to look at).
struct PartitionFile(std::fs::File);

impl SectorWriter for PartitionFile {
    type Error = std::io::Error;

    fn write(&mut self, first: u32, data: &[u8]) -> Result<(), std::io::Error> {
        use std::io::{Seek, SeekFrom, Write};
        if first < PARTITION_START {
            return Ok(()); // the MBR is not part of the volume
        }
        self.0.seek(SeekFrom::Start(u64::from(first - PARTITION_START) * SECTOR as u64))?;
        self.0.write_all(data)
    }
}

/// `fsck.fat` (from dosfstools) finds nothing to complain about. Skipped where it is not installed.
#[test]
fn fsck_fat_accepts_the_volume() {
    if std::process::Command::new("fsck.fat").arg("--help").output().is_err() {
        eprintln!("fsck.fat is not installed: skipped");
        return;
    }
    for bytes in [100 * MB, 2 * GB] {
        let total = sectors(bytes);
        let path = std::env::temp_dir().join(format!("mg-fatfmt-{}-{bytes}.img", std::process::id()));
        let file = std::fs::File::create(&path).unwrap();
        let l = Layout::for_card::<()>(total).unwrap();
        file.set_len(u64::from(l.partition_sectors) * SECTOR as u64).unwrap();
        let mut dev = PartitionFile(file);
        format(&mut dev, total, 0xCAFE_F00D, &mut |_, _| {}).unwrap();
        drop(dev);
        let out = std::process::Command::new("fsck.fat").arg("-n").arg("-v").arg(&path).output().unwrap();
        let _ = std::fs::remove_file(&path);
        assert!(out.status.success(), "{bytes} bytes: fsck.fat says\n{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    }
}
