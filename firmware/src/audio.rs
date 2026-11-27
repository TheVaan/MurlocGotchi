//! Task 9: audio output. ES8311 codec (DAC -> PA -> speaker) fed over I2S0 with a circular DMA
//! buffer, 16 kHz, 16 bit, stereo (left = right). The codec itself is set up by
//! `hw-drivers::es8311`; I2S has to run first because the codec derives its clock from BCLK.
//!
//! The buffer is small (64 ms) and refilled from the main loop, so a new sound starts within a
//! few dozen milliseconds; the amplifier (GPIO 46) is on only while sound plays.
use alloc::boxed::Box;
use esp_hal::{
    dma::DmaTransferTxCircular,
    dma_circular_buffers_chunk_size,
    gpio::{Level, Output, OutputConfig},
    i2s::master::{Channels, Config, DataFormat, I2s, I2sTx},
    peripherals::{DMA_CH1, GPIO42, GPIO45, GPIO46, GPIO8, GPIO9, I2S0},
    time::Rate,
    Blocking,
};
use murlocgotchi_assets_format::sound::{Player, GAME_RATE};
use murlocgotchi_hw_drivers::es8311::SAMPLE_RATE;
use murlocgotchi_hw_drivers::tone::{note, Note, ToneSynth};
use murlocgotchi_ui::Bytes;

/// The bytes of a sound file from the asset cache, as the player wants them.
pub struct SoundBytes(pub Bytes);

impl AsRef<[u8]> for SoundBytes {
    fn as_ref(&self) -> &[u8] {
        self.0.as_slice()
    }
}

/// What plays next: a note sequence of the synthesizer or a sound file.
enum Voice {
    Notes(&'static [Note]),
    Pcm(Player<SoundBytes>),
}

/// Size of the circular DMA buffer in bytes (stereo i16 = 4 bytes per frame): 256 ms.
const BUF_BYTES: usize = 16384;
/// One DMA descriptor covers this many bytes (16 ms). esp-hal reports free space in whole
/// descriptors, so this is the granularity of the refill.
const CHUNK_BYTES: usize = 1024;
/// How much audio is kept queued in the ring while nothing plays: a sound that starts now is
/// heard after at most this long (32 ms).
const IDLE_QUEUE_BYTES: usize = 2048;
/// ... and while a sound plays: 160 ms. A long job in the main loop (a full redraw takes 86 ms,
/// a save to flash about as long) must not let the ring run dry: the hardware would play old
/// audio again, which is the crackle heard in the middle of sounds (measured with a recording,
/// docs/HARDWARE.md). The sound is still heard right away: it is queued behind the idle part
/// only.
const PLAY_QUEUE_BYTES: usize = 10240;
/// Amplitude of the square waves (full scale is 32767); about -19 dBFS.
const AMPLITUDE: i16 = 3500;
/// The amplifier stays on this long after the last note: it must cover the queued audio, and
/// sounds that follow quickly then need no start-up wait.
const PA_HOLD_US: u64 = 5_000_000;
/// After the amplifier is switched on it needs about 100 ms before it passes sound (measured:
/// the first 60-100 ms of every sound were inaudible with a 6 ms wait). Silence is streamed
/// meanwhile.
const PA_STARTUP_US: u64 = 150_000;

// Measured on the board: an 880 Hz beep of 20 ms is not heard, 40 ms and longer are. Tones
// below ~600 Hz are weak on the small speaker. So: nothing shorter than ~60 ms, and rests
// between notes so they can be told apart.
pub const TAP: &[Note] = &[note(880, 60)];
pub const SWIPE: &[Note] = &[note(784, 60), note(0, 20), note(988, 80)];
/// Played when the device is shaken (task 11): three rising chirps.
pub const SHAKE: &[Note] = &[note(784, 60), note(0, 25), note(988, 60), note(0, 25), note(1319, 120)];
/// Steady soft ticks (task 10b): a refill that comes too late is audible as a stutter in it.
pub const AMBIENT: &[Note] = &[
    note(659, 100),
    note(0, 400),
    note(659, 100),
    note(0, 400),
    note(659, 100),
    note(0, 400),
    note(659, 100),
    note(0, 400),
];
pub const JINGLE: &[Note] = &[
    note(659, 100),
    note(0, 30),
    note(784, 100),
    note(0, 30),
    note(988, 100),
    note(0, 30),
    note(1319, 200),
];

pub struct Audio {
    transfer: DmaTransferTxCircular<'static, I2sTx<'static, Blocking>>,
    synth: ToneSynth,
    /// The sound file that plays now (the synthesizer is silent then).
    pcm: Option<Player<SoundBytes>>,
    pa: Output<'static>,
    pa_on: bool,
    /// A sound waiting for the amplifier to come up, and the time it may start.
    pending: Option<Voice>,
    pending_at_us: u64,
    /// Time since which nothing has been playing (0 = playing or never started).
    idle_since_us: u64,
    /// Sounds started so far (for the status line).
    pub played: u32,
    /// Frames (stereo samples) pushed to the DMA buffer.
    pub frames: u64,
    /// Free bytes reported by the last refill, and how often the DMA query failed.
    pub last_free: usize,
    pub errors: u32,
    /// Longest time between two refills and how many were later than the DMA buffer lasts
    /// (the circular buffer then replays old data: audible as a stutter while sound plays).
    last_service_us: u64,
    max_gap_us: u64,
    late: u32,
    /// Largest free space seen at a refill since the last report: the buffer held the least
    /// audio then (`BUF_BYTES - max_free`). Near zero = the DMA was about to run dry.
    max_free: usize,
    /// Where the DMA buffer and its descriptors live (internal RAM is 0x3FC8_0000..0x3FD0_0000,
    /// PSRAM is 0x3C00_0000..0x3E00_0000).
    pub buf_addr: usize,
    pub desc_addr: usize,
}

/// A refill later than this (µs) lets the ring run dry while a sound plays (160 ms are queued).
const LATE_GAP_US: u64 = 140_000;

impl Audio {
    /// Start I2S0 (BCLK, WS, DOUT, MCLK) with DMA channel 1 and prepare the amplifier pin.
    /// The caller must initialise the codec afterwards.
    pub fn start(
        i2s0: I2S0<'static>,
        dma: DMA_CH1<'static>,
        mclk: GPIO42<'static>,
        bclk: GPIO9<'static>,
        ws: GPIO45<'static>,
        dout: GPIO8<'static>,
        pa: GPIO46<'static>,
    ) -> Result<Self, &'static str> {
        let (_, _, tx_buffer, tx_descriptors) =
            dma_circular_buffers_chunk_size!(0, BUF_BYTES, CHUNK_BYTES);
        let config = Config::new_tdm_philips()
            .with_sample_rate(Rate::from_hz(SAMPLE_RATE))
            .with_data_format(DataFormat::Data16Channel16)
            .with_channels(Channels::STEREO);
        let i2s = I2s::new(i2s0, dma, config).map_err(|_| "i2s config")?.with_mclk(mclk);
        let buf_addr = tx_buffer.as_ptr() as usize;
        let desc_addr = tx_descriptors.as_ptr() as usize;
        let tx = i2s.i2s_tx.with_bclk(bclk).with_ws(ws).with_dout(dout).build(tx_descriptors);

        // The transfer borrows the I2S channel and the buffer for as long as it runs: leak both
        // so the borrow is 'static and the transfer can live inside this struct.
        let tx: &'static mut I2sTx<'static, Blocking> = Box::leak(Box::new(tx));
        let buffer: &'static &'static mut [u8; BUF_BYTES] = Box::leak(Box::new(tx_buffer));
        let transfer = tx.write_dma_circular(buffer).map_err(|_| "i2s dma start")?;

        Ok(Self {
            transfer,
            synth: ToneSynth::new(SAMPLE_RATE, AMPLITUDE),
            pcm: None,
            pa: Output::new(pa, Level::Low, OutputConfig::default()),
            pa_on: false,
            pending: None,
            pending_at_us: 0,
            idle_since_us: 0,
            played: 0,
            frames: 0,
            last_free: 0,
            errors: 0,
            last_service_us: 0,
            max_gap_us: 0,
            late: 0,
            max_free: 0,
            buf_addr,
            desc_addr,
        })
    }

    pub fn pa_on(&self) -> bool {
        self.pa_on
    }

    /// Switch the amplifier off at once and drop a sound that was waiting (before sleeping).
    pub fn shutdown_pa(&mut self) {
        self.pa.set_low();
        self.pa_on = false;
        self.pending = None;
        self.pcm = None;
        self.synth.start(&[]);
        self.idle_since_us = 0;
    }

    /// True while a sound is playing or waiting for the amplifier.
    pub fn is_busy(&self) -> bool {
        self.synth.busy() || self.pcm.is_some() || self.pending.is_some()
    }

    /// Longest gap between refills (µs), the number of refills that came too late and the least
    /// audio the buffer held at a refill (ms) since the last call; resets all three.
    pub fn take_gap_stats(&mut self) -> (u64, u32, u64) {
        let queue_min_ms = (BUF_BYTES - self.max_free.min(BUF_BYTES)) as u64 / 4 * 1000 / SAMPLE_RATE as u64;
        let r = (self.max_gap_us, self.late, queue_min_ms);
        self.max_gap_us = 0;
        self.late = 0;
        self.max_free = 0;
        r
    }

    /// Start a note sequence (replaces the current sound). If the amplifier is off it is switched
    /// on and the sound starts [`PA_STARTUP_US`] later, otherwise right away.
    pub fn play(&mut self, notes: &'static [Note], now_us: u64) {
        self.start_voice(Voice::Notes(notes), now_us);
    }

    /// Start a sound file (replaces the current sound), `gain` scales it (256 = unchanged).
    /// Returns false if the file is no sound the player can use (damaged, not 16 kHz); nothing
    /// changes then and the caller can use the notes instead.
    pub fn play_pcm(&mut self, file: Bytes, gain: u16, now_us: u64) -> bool {
        match Player::new(SoundBytes(file), GAME_RATE, gain) {
            Ok(player) => {
                self.start_voice(Voice::Pcm(player), now_us);
                true
            }
            Err(_) => false,
        }
    }

    fn start_voice(&mut self, voice: Voice, now_us: u64) {
        self.played += 1;
        self.idle_since_us = 0;
        if self.pa_on && self.pending.is_none() {
            self.begin(voice);
            return;
        }
        if !self.pa_on {
            self.pa.set_high();
            self.pa_on = true;
            self.pending_at_us = now_us + PA_STARTUP_US;
        }
        self.pending = Some(voice);
    }

    /// Let the voice sound from now on (the other kind goes quiet).
    fn begin(&mut self, voice: Voice) {
        match voice {
            Voice::Notes(notes) => {
                self.pcm = None;
                self.synth.start(notes);
            }
            Voice::Pcm(player) => {
                self.synth.start(&[]);
                self.pcm = Some(player);
            }
        }
    }

    /// Keep the DMA buffer topped up; call at least every ~30 ms. Also switches the amplifier
    /// off when nothing has played for a while.
    pub fn service(&mut self, now_us: u64) {
        if self.last_service_us != 0 {
            let gap = now_us.saturating_sub(self.last_service_us);
            self.max_gap_us = self.max_gap_us.max(gap);
            if gap > LATE_GAP_US {
                self.late += 1;
            }
        }
        self.last_service_us = now_us;
        if self.pending.is_some() && now_us >= self.pending_at_us {
            if let Some(voice) = self.pending.take() {
                self.begin(voice);
            }
        }
        let free = match self.transfer.available() {
            Ok(f) => f,
            Err(_) => {
                self.errors += 1;
                0
            }
        };
        self.last_free = free;
        self.max_free = self.max_free.max(free);
        // refill up to the queue depth that fits now (deep while a sound plays, shallow otherwise)
        let queued = BUF_BYTES.saturating_sub(free);
        let depth = if self.synth.busy() || self.pcm.is_some() { PLAY_QUEUE_BYTES } else { IDLE_QUEUE_BYTES };
        let room = depth.saturating_sub(queued).min(free) & !3;
        if room >= 4 {
            let mut want = room;
            let synth = &mut self.synth;
            let pcm = &mut self.pcm;
            let mut pushed_frames = 0u64;
            // The free space can wrap around the end of the ring, so it may take two pushes.
            for _ in 0..2 {
                if want < 4 {
                    break;
                }
                let n = self
                    .transfer
                    .push_with(|buf| {
                        let frames = (buf.len().min(want)) / 4;
                        let mut mono = [0i16; 128];
                        let mut done = 0;
                        while done < frames {
                            let n = (frames - done).min(mono.len());
                            if let Some(p) = pcm.as_mut() {
                                p.render(&mut mono[..n]);
                                if p.finished() {
                                    *pcm = None;
                                }
                            } else {
                                synth.render(&mut mono[..n]);
                            }
                            for (i, s) in mono[..n].iter().enumerate() {
                                let b = s.to_le_bytes();
                                let o = (done + i) * 4;
                                buf[o..o + 4].copy_from_slice(&[b[0], b[1], b[0], b[1]]);
                            }
                            done += n;
                        }
                        frames * 4
                    })
                    .unwrap_or(0);
                pushed_frames += (n / 4) as u64;
                want = want.saturating_sub(n);
                if n == 0 {
                    break;
                }
            }
            self.frames += pushed_frames;
        }

        if self.synth.busy() || self.pcm.is_some() || self.pending.is_some() {
            self.idle_since_us = 0;
        } else if self.pa_on {
            if self.idle_since_us == 0 {
                self.idle_since_us = now_us.max(1);
            } else if now_us.saturating_sub(self.idle_since_us) > PA_HOLD_US {
                self.pa.set_low();
                self.pa_on = false;
            }
        }
    }
}
