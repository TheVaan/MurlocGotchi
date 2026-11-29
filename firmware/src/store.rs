//! Saving the game in flash.
//!
//! The data partition `mgsave` (see `partitions.csv`) is a ring of 4 KB sectors; each save goes
//! into the next sector, so frequent saving wears all of them evenly (16 sectors and a save every
//! few minutes last well over ten years). The record format, the choice of the newest valid
//! record and the protection against a power loss in the middle of a write are in
//! `murlocgotchi_core::save`; this file only does the flash access.
use alloc::vec;
use alloc::vec::Vec;
use embedded_storage::nor_flash::{NorFlash, ReadNorFlash};
use esp_bootloader_esp_idf::partitions::{self, DataPartitionSubType, PartitionType};
use esp_hal::peripherals::FLASH;
use esp_storage::FlashStorage;
use murlocgotchi_core::save::{self, LoadError, Loaded, SaveData, MAX_RECORD_LEN};

/// Flash sectors are erased as a whole.
const SECTOR: u32 = 4096;
/// Used if the partition table has no `mgsave` entry (it was flashed with the default table).
const FALLBACK_BASE: u32 = 0x40_0000;
const FALLBACK_SLOTS: usize = 16;
/// A ring never has more slots than this (the partition would be oversized).
const MAX_SLOTS: usize = 64;

pub struct Store {
    flash: FlashStorage<'static>,
    base: u32,
    slots: usize,
    latest: Option<Loaded>,
    /// False after finding a save that cannot be read (newer or older version, damaged): nothing is
    /// written, so it stays intact.
    writable: bool,
    /// Saves done and failed, for the status line.
    pub saves: u32,
    pub errors: u32,
    /// Where the partition came from, for the log.
    pub source: &'static str,
}

/// Read the start of every sector and pick the newest valid record.
fn read_ring(flash: &mut FlashStorage<'static>, base: u32, slots: usize) -> Result<Loaded, LoadError> {
    // The first MAX_RECORD_LEN bytes of every sector hold its record.
    let mut raw: Vec<Vec<u8>> = Vec::with_capacity(slots);
    for i in 0..slots {
        let mut buf = vec![0xFFu8; MAX_RECORD_LEN];
        if flash.read(base + i as u32 * SECTOR, &mut buf).is_err() {
            buf.fill(0);
        }
        raw.push(buf);
    }
    let refs: Vec<&[u8]> = raw.iter().map(|v| v.as_slice()).collect();
    save::load_best(&refs)
}

impl Store {
    /// Open the flash, find the partition and read the saved game. The result says what was
    /// found; the store is usable in every case (it writes unless an unreadable save was found).
    pub fn open(flash: FLASH<'static>) -> (Store, Result<Loaded, LoadError>) {
        let mut flash = FlashStorage::new(flash);
        let mut table = [0u8; partitions::PARTITION_TABLE_MAX_LEN];
        let (mut base, mut slots, mut source) = (FALLBACK_BASE, FALLBACK_SLOTS, "fallback");
        if let Ok(pt) = partitions::read_partition_table(&mut flash, &mut table) {
            if let Some(p) = pt.iter().find(|p| {
                p.partition_type() == PartitionType::Data(DataPartitionSubType::Undefined) && p.label_as_str() == "mgsave"
            }) {
                base = p.offset();
                slots = ((p.len() / SECTOR) as usize).clamp(2, MAX_SLOTS);
                source = "partition table";
            }
        }

        let found = read_ring(&mut flash, base, slots);
        let latest = found.as_ref().ok().cloned();
        // anything but "never saved" stays untouched until the player agrees (erase_all)
        let writable = !found.as_ref().err().is_some_and(|e| e.keeps_old_save());
        (Store { flash, base, slots, latest, writable, saves: 0, errors: 0, source }, found)
    }

    /// Check the protection against a power loss in the middle of a write, on the real flash:
    /// for several cut points, erase the next sector and write only part of a record into it (what
    /// a power loss leaves behind), read the whole ring again and see that the latest good save
    /// is found unharmed. Ends with a normal save. Needs a saved game to start from; returns
    /// (cut points that passed, cut points that failed).
    pub fn selftest(&mut self, data: &SaveData) -> (u32, u32) {
        if !self.writable || self.latest.is_none() {
            return (0, 0);
        }
        let (mut ok, mut bad) = (0, 0);
        // Cuts inside the record (it is 66 bytes long); writes are in steps of 4 bytes.
        for cut in [0usize, 4, 12, 40, 56, 64] {
            let before = self.latest.clone();
            let (slot, seq) = save::next_write(self.latest.as_ref(), self.slots);
            let mut rec = [0xFFu8; MAX_RECORD_LEN];
            if save::encode(data, seq, &mut rec).is_err() {
                bad += 1;
                continue;
            }
            let off = self.base + slot as u32 * SECTOR;
            let torn = self.flash.erase(off, off + SECTOR).is_ok() && (cut == 0 || self.flash.write(off, &rec[..cut]).is_ok());
            let found = read_ring(&mut self.flash, self.base, self.slots);
            let unharmed = torn
                && matches!((&found, &before), (Ok(f), Some(b)) if f.seq == b.seq && f.data == b.data && f.slot == b.slot);
            if unharmed {
                ok += 1;
            } else {
                bad += 1;
            }
            // the slot holds a cut record now; the next real save overwrites it
        }
        if self.save(data).is_err() {
            bad += 1;
        }
        (ok, bad)
    }

    /// Erase every sector of the ring (an unreadable saved game is gone for good) and
    /// make the store writable again. Blocks for the time of the erase (about a second).
    pub fn erase_all(&mut self) -> Result<(), &'static str> {
        let end = self.base + self.slots as u32 * SECTOR;
        self.flash.erase(self.base, end).map_err(|_| "erase failed")?;
        self.latest = None;
        self.writable = true;
        Ok(())
    }

    pub fn slots(&self) -> usize {
        self.slots
    }

    pub fn writable(&self) -> bool {
        self.writable
    }

    /// The sequence number of the last good record (0 = none yet).
    pub fn sequence(&self) -> u32 {
        self.latest.as_ref().map_or(0, |l| l.seq)
    }

    /// Write `data` into the next sector of the ring and check it by reading it back. Blocks for
    /// the time of a sector erase (tens of milliseconds): not during a touch or a sound.
    pub fn save(&mut self, data: &SaveData) -> Result<(), &'static str> {
        if !self.writable {
            return Err("unreadable save kept, not overwritten");
        }
        let (slot, seq) = save::next_write(self.latest.as_ref(), self.slots);
        let mut rec = [0xFFu8; MAX_RECORD_LEN];
        save::encode(data, seq, &mut rec).map_err(|_| "record does not fit")?;
        let off = self.base + slot as u32 * SECTOR;
        self.flash.erase(off, off + SECTOR).map_err(|_| "erase failed")?;
        self.flash.write(off, &rec).map_err(|_| "write failed")?;
        let mut check = [0u8; MAX_RECORD_LEN];
        self.flash.read(off, &mut check).map_err(|_| "read-back failed")?;
        match save::decode(&check) {
            Ok((back, s)) if s == seq && back == *data => {
                self.latest = Some(Loaded { data: data.clone(), seq, slot });
                self.saves += 1;
                Ok(())
            }
            _ => Err("read-back differs"),
        }
    }
}
