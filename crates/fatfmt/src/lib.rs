//! Formatting an SD card as FAT32: an MBR with one partition and an empty file system in it.
//!
//! The firmware reads the card with `embedded-sdmmc`, which wants an MBR and a FAT volume in the
//! first partition. A card that has none (new from the shop as exFAT, or wiped) gets one here, on
//! the player's request. Nothing in this crate touches hardware: the sectors go out through
//! [`SectorWriter`], so the result can be mounted and checked on the PC.
//!
//! The layout is the usual one of Windows and `mkfs.fat`:
//!
//! - the partition starts at sector 8192 (4 MiB), a multiple of every erase block size of cards;
//! - 32 reserved sectors with the boot sector (and its backup at sector 6) and the FSInfo sector
//!   (backup at sector 7), two FATs, the root directory in cluster 2;
//! - the cluster size is the smallest one that keeps the cluster count at 262144 or below. The FATs
//!   (4 bytes a cluster, written twice) are most of what is written, and a card writes about 260 KB
//!   a second, so fewer clusters make a faster format; the game's files are far larger than a
//!   cluster anyway.
//!
//! The order of the writes is chosen for a power loss: sector 0 is wiped first and the new MBR comes
//! last, so a card whose format was interrupted shows up as unformatted again, never as a broken
//! volume.
#![cfg_attr(not(test), no_std)]

extern crate alloc;

use alloc::vec;

/// Bytes in a sector.
pub const SECTOR: usize = 512;
/// The partition starts at this sector.
pub const PARTITION_START: u32 = 8192;
const RESERVED: u32 = 32;
const FATS: u32 = 2;
/// Below this many clusters the volume would be FAT16 by the rules of the format.
const MIN_CLUSTERS: u32 = 65_525;
/// The cluster size is chosen to stay at or below this count, if a cluster of 32 KB allows it.
const WANTED_CLUSTERS: u32 = 262_144;
const MAX_CLUSTERS: u32 = 0x0FFF_FFF5;
/// Sectors written by one call (a multi-block write on the card).
const CHUNK_SECTORS: u32 = 64;
/// The volume label in the boot sector: none, as `mkfs.fat` writes it (a label there without one in
/// the root directory is what `fsck.fat` complains about).
const LABEL: &[u8; 11] = b"NO NAME    ";

/// Where the sectors of the card are written.
pub trait SectorWriter {
    type Error;

    /// Write `data` (a whole number of sectors) from sector `first` on.
    fn write(&mut self, first: u32, data: &[u8]) -> Result<(), Self::Error>;
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error<E> {
    /// Under about 34 MB there is no FAT32.
    TooSmall,
    /// More clusters than FAT32 can address (cannot happen with an SD card).
    TooBig,
    /// The card refused a write.
    Device(E),
}

/// Where everything goes on a card of a given size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layout {
    pub total_sectors: u32,
    pub partition_sectors: u32,
    pub sectors_per_cluster: u32,
    pub fat_sectors: u32,
    pub clusters: u32,
}

impl Layout {
    /// The layout for a card of `total_sectors` sectors, if it can hold one.
    pub fn for_card<E>(total_sectors: u32) -> Result<Layout, Error<E>> {
        let partition = total_sectors.saturating_sub(PARTITION_START);
        if partition < RESERVED + 2 {
            return Err(Error::TooSmall);
        }
        let mut chosen = None;
        for spc in [1u32, 2, 4, 8, 16, 32, 64] {
            // the formula of the FAT specification for the size of one FAT
            let tmp1 = partition - RESERVED;
            let tmp2 = (256 * spc + FATS) / 2;
            let fat_sectors = tmp1.div_ceil(tmp2);
            let data = partition.saturating_sub(RESERVED + FATS * fat_sectors);
            let layout = Layout { total_sectors, partition_sectors: partition, sectors_per_cluster: spc, fat_sectors, clusters: data / spc };
            chosen = Some(layout);
            if layout.clusters <= WANTED_CLUSTERS {
                break;
            }
        }
        let layout = chosen.ok_or(Error::TooSmall)?;
        if layout.clusters < MIN_CLUSTERS {
            return Err(Error::TooSmall);
        }
        if layout.clusters > MAX_CLUSTERS {
            return Err(Error::TooBig);
        }
        Ok(layout)
    }

    /// The first sector of FAT number `i` (0 or 1).
    pub fn fat_start(&self, i: u32) -> u32 {
        PARTITION_START + RESERVED + i * self.fat_sectors
    }

    /// The first sector of the data area (cluster 2, the root directory).
    pub fn data_start(&self) -> u32 {
        PARTITION_START + RESERVED + FATS * self.fat_sectors
    }

    /// How many sectors [`format`] writes in all, for a progress bar.
    pub fn sectors_to_write(&self) -> u32 {
        1 + RESERVED + FATS * self.fat_sectors + self.sectors_per_cluster + 1
    }

    /// Bytes the volume offers for files.
    pub fn capacity_bytes(&self) -> u64 {
        u64::from(self.clusters) * u64::from(self.sectors_per_cluster) * SECTOR as u64
    }
}

fn put16(b: &mut [u8], at: usize, v: u16) {
    b[at..at + 2].copy_from_slice(&v.to_le_bytes());
}

fn put32(b: &mut [u8], at: usize, v: u32) {
    b[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

fn boot_sector(l: &Layout, volume_id: u32, out: &mut [u8]) {
    out[0..3].copy_from_slice(&[0xEB, 0x58, 0x90]);
    out[3..11].copy_from_slice(b"MSWIN4.1");
    put16(out, 11, SECTOR as u16);
    out[13] = l.sectors_per_cluster as u8;
    put16(out, 14, RESERVED as u16);
    out[16] = FATS as u8;
    // root entries (17) and the 16-bit sector count (19) stay 0 in FAT32
    out[21] = 0xF8; // fixed disk
    put16(out, 24, 63);
    put16(out, 26, 255);
    put32(out, 28, PARTITION_START);
    put32(out, 32, l.partition_sectors);
    put32(out, 36, l.fat_sectors);
    put32(out, 44, 2); // root directory cluster
    put16(out, 48, 1); // FSInfo sector
    put16(out, 50, 6); // backup boot sector
    out[64] = 0x80;
    out[66] = 0x29;
    put32(out, 67, volume_id);
    out[71..82].copy_from_slice(LABEL);
    out[82..90].copy_from_slice(b"FAT32   ");
    out[510] = 0x55;
    out[511] = 0xAA;
}

fn fs_info(l: &Layout, out: &mut [u8]) {
    put32(out, 0, 0x4161_5252);
    put32(out, 484, 0x6141_7272);
    put32(out, 488, l.clusters - 1); // the root directory takes cluster 2
    put32(out, 492, 3);
    out[510] = 0x55;
    out[511] = 0xAA;
}

fn mbr(l: &Layout, volume_id: u32, out: &mut [u8]) {
    put32(out, 440, volume_id);
    let p = &mut out[446..462];
    p[0] = 0x00; // not bootable
    p[1..4].copy_from_slice(&[0xFE, 0xFF, 0xFF]); // CHS of the start: "look at the LBA"
    p[4] = 0x0C; // FAT32 with LBA
    p[5..8].copy_from_slice(&[0xFE, 0xFF, 0xFF]);
    put32(p, 8, PARTITION_START);
    put32(p, 12, l.partition_sectors);
    out[510] = 0x55;
    out[511] = 0xAA;
}

/// Format the card of `total_sectors` sectors. `volume_id` is the serial number written into the
/// boot sector (any number). `progress(done, total)` is called after every write, with the sector
/// counts of [`Layout::sectors_to_write`].
pub fn format<W: SectorWriter>(
    w: &mut W,
    total_sectors: u32,
    volume_id: u32,
    progress: &mut dyn FnMut(u32, u32),
) -> Result<Layout, Error<W::Error>> {
    let l = Layout::for_card::<W::Error>(total_sectors)?;
    let total = l.sectors_to_write();
    let mut done = 0u32;
    let mut write = |w: &mut W, first: u32, data: &[u8]| -> Result<(), Error<W::Error>> {
        w.write(first, data).map_err(Error::Device)?;
        done += (data.len() / SECTOR) as u32;
        progress(done, total);
        Ok(())
    };

    // 1. wipe the MBR: from here until the end the card counts as unformatted
    write(w, 0, &[0u8; SECTOR])?;

    // 2. the reserved sectors: boot sector and FSInfo, both twice, the rest empty
    let mut reserved = vec![0u8; RESERVED as usize * SECTOR];
    boot_sector(&l, volume_id, &mut reserved[..SECTOR]);
    fs_info(&l, &mut reserved[SECTOR..2 * SECTOR]);
    let (head, tail) = reserved.split_at_mut(6 * SECTOR);
    tail[..SECTOR].copy_from_slice(&head[..SECTOR]);
    tail[SECTOR..2 * SECTOR].copy_from_slice(&head[SECTOR..2 * SECTOR]);
    write(w, PARTITION_START, &reserved)?;
    drop(reserved);

    // 3. both FATs: the first three entries, the rest empty. Chunks are as long as the other zeros.
    let mut zeros = vec![0u8; CHUNK_SECTORS as usize * SECTOR];
    for fat in 0..FATS {
        let start = l.fat_start(fat);
        let mut at = 0;
        while at < l.fat_sectors {
            let n = (l.fat_sectors - at).min(CHUNK_SECTORS);
            if at == 0 {
                put32(&mut zeros, 0, 0x0FFF_FFF8); // media byte
                put32(&mut zeros, 4, 0x0FFF_FFFF);
                put32(&mut zeros, 8, 0x0FFF_FFFF); // the root directory: one cluster, the end
            }
            write(w, start + at, &zeros[..n as usize * SECTOR])?;
            if at == 0 {
                zeros[..12].fill(0);
            }
            at += n;
        }
    }

    // 4. the root directory (cluster 2): empty
    write(w, l.data_start(), &zeros[..l.sectors_per_cluster as usize * SECTOR])?;

    // 5. the MBR, last
    let mut first = [0u8; SECTOR];
    mbr(&l, volume_id, &mut first);
    write(w, 0, &first)?;
    Ok(l)
}

#[cfg(test)]
mod tests;
