//! DWD seeds (`docs/formats/dwd.md`): header variants (versions, rates, channel and sample
//! layouts, data offsets, trailing bytes) and every rejection the spec lists.

use park_formats::dwd::{Dwd, SIGNATURE};

use super::{Bytes, Seed, len32};

/// Size of the fixed header, up to and including the data offset field.
const FIXED_HEADER: usize = 50;

pub fn accepts(data: &[u8]) -> bool {
    Dwd::parse(data).is_ok()
}

/// Every header field, so seeds can vary each independently.
#[derive(Debug, Clone)]
pub struct Header {
    pub version: (u8, u8),
    pub id: u32,
    pub reserved: u8,
    pub compression: u8,
    pub sample_rate: u16,
    pub channels: u8,
    pub bits: u8,
    pub peak: u16,
    /// `None`: frames × channels × bytes per sample.
    pub len: Option<u32>,
    pub frames: u32,
    /// `None`: right after `extra`.
    pub offset: Option<u32>,
    /// Bytes between the fixed header (50 bytes) and the data.
    pub extra: Vec<u8>,
}

impl Default for Header {
    /// The layout observed in the retail files: 1.0, 22,050 Hz mono 8-bit, data at 56.
    fn default() -> Self {
        Self {
            version: (1, 0),
            id: 0x5EED_0001,
            reserved: 0,
            compression: 0,
            sample_rate: 22_050,
            channels: 1,
            bits: 8,
            peak: 0,
            len: None,
            frames: 0,
            offset: None,
            extra: vec![0; 6],
        }
    }
}

impl Header {
    /// The header, then `samples` (raw bytes), then `trailing`.
    pub fn file(&self, samples: &[u8], trailing: &[u8]) -> Vec<u8> {
        let frame_size = u32::from(self.channels) * u32::from(self.bits / 8);
        let len = self.len.unwrap_or_else(|| self.frames.saturating_mul(frame_size));
        let offset = self.offset.unwrap_or_else(|| len32(FIXED_HEADER + self.extra.len()));
        let mut b = Bytes::new();
        b.raw(SIGNATURE)
            .u8(self.version.0)
            .u8(self.version.1)
            .u32(self.id)
            .u8(self.reserved)
            .u8(self.compression)
            .u16(self.sample_rate)
            .u8(self.channels)
            .u8(self.bits)
            .u16(self.peak)
            .u32(len)
            .u32(self.frames)
            .u32(offset)
            .raw(&self.extra)
            .raw(samples)
            .raw(trailing);
        b.into_vec()
    }

    /// A header for `samples` with `frames` set to match this header's layout.
    fn with_samples(mut self, samples: &[u8]) -> (Self, Vec<u8>) {
        let frame_size = (usize::from(self.channels) * usize::from(self.bits / 8)).max(1);
        self.frames = len32(samples.len() / frame_size);
        self.peak =
            samples.iter().map(|&s| u16::from(s.cast_signed().unsigned_abs())).max().unwrap_or(0);
        (self, samples.to_vec())
    }
}

/// A short tone as signed 8-bit samples (a triangle wave, so no floating point).
fn tone(n: usize, period: usize) -> Vec<u8> {
    let period = period.max(4);
    (0..n)
        .map(|i| {
            let phase = i % period;
            let half = period / 2;
            let level = if phase < half { phase } else { period - phase };
            let scaled = (level * 200 / half.max(1)).min(200);
            (i16::try_from(scaled).unwrap_or(0) - 100).to_le_bytes()[0]
        })
        .collect()
}

pub fn seeds() -> Vec<Seed> {
    let mut out = valid();
    out.extend(invalid());
    out
}

fn sound(name: &str, header: Header, samples: &[u8], trailing: &[u8]) -> Seed {
    let (header, samples) = header.with_samples(samples);
    Seed::valid(name, header.file(&samples, trailing))
}

fn valid() -> Vec<Seed> {
    let beep = tone(64, 16);
    let mut out = vec![
        sound("retail-layout", Header::default(), &beep, &[]),
        sound("one-second", Header::default(), &tone(22_050, 50), &[]),
        sound("silence-empty", Header::default(), &[], &[]),
        sound("offset-50", Header { extra: Vec::new(), ..Header::default() }, &beep, &[]),
        sound("offset-200", Header { extra: (0..150).collect(), ..Header::default() }, &beep, &[]),
        sound("trailing-bytes", Header::default(), &beep, b"tail"),
    ];
    for (name, channels, bits) in
        [("stereo-8", 2, 8), ("mono-16", 1, 16), ("stereo-16", 2, 16), ("channels-255-16", 255, 16)]
    {
        out.push(sound(name, Header { channels, bits, ..Header::default() }, &tone(1020, 34), &[]));
    }
    for rate in [0, 1, 11_025, 44_100, u16::MAX] {
        out.push(sound(
            &format!("rate-{rate}"),
            Header { sample_rate: rate, ..Header::default() },
            &beep,
            &[],
        ));
    }
    for (name, version) in
        [("version-0-0", (0, 0)), ("version-2-5", (2, 5)), ("version-max", (255, 255))]
    {
        out.push(sound(name, Header { version, ..Header::default() }, &beep, &[]));
    }
    out.push(sound(
        "odd-fields",
        Header { id: u32::MAX, reserved: 0xFF, ..Header::default() },
        &beep,
        &[],
    ));
    // Peak is stored, not checked: a wrong value parses.
    let (header, samples) = Header::default().with_samples(&beep);
    out.push(Seed::valid("peak-max", Header { peak: u16::MAX, ..header }.file(&samples, &[])));
    // Data placed after a gap instead of right after the header.
    let (header, samples) = Header::default().with_samples(&beep);
    let gapped = Header { offset: Some(64 + 56), ..header };
    out.push(Seed::valid("data-after-gap", gapped.file(&[0; 64], &samples)));
    out
}

fn invalid() -> Vec<Seed> {
    let beep = tone(32, 8);
    let good = Header::default().with_samples(&beep);
    let bad = |name: &str, edit: fn(&mut Header)| {
        let mut header = good.0.clone();
        edit(&mut header);
        Seed::invalid(name, header.file(&good.1, &[]))
    };
    let file = good.0.file(&good.1, &[]);
    let mut wrong_signature = file.clone();
    if let Some(byte) = wrong_signature.get_mut(23) {
        *byte = 0x1B;
    }
    vec![
        Seed::invalid("empty-file", Vec::new()),
        Seed::invalid("signature-only", SIGNATURE.to_vec()),
        Seed::invalid("wrong-signature", wrong_signature),
        Seed::invalid(
            "truncated-header",
            file.get(..FIXED_HEADER - 1).unwrap_or_default().to_vec(),
        ),
        Seed::invalid("truncated-data", file.get(..file.len() - 1).unwrap_or_default().to_vec()),
        bad("compressed-1", |h| h.compression = 1),
        bad("compressed-255", |h| h.compression = 255),
        bad("channels-0", |h| h.channels = 0),
        bad("bits-0", |h| h.bits = 0),
        bad("bits-4", |h| h.bits = 4),
        bad("bits-12", |h| h.bits = 12),
        bad("bits-24", |h| h.bits = 24),
        bad("bits-32", |h| h.bits = 32),
        bad("length-mismatch", |h| h.len = Some(h.frames + 1)),
        // 16-bit samples, but the length counts one byte per frame.
        bad("length-mismatch-16", |h| {
            h.bits = 16;
            h.len = Some(h.frames);
        }),
        bad("frames-max", |h| {
            h.frames = u32::MAX;
            h.len = Some(u32::MAX);
        }),
        bad("offset-inside-header", |h| h.offset = Some(10)),
        bad("offset-max", |h| h.offset = Some(u32::MAX)),
        bad("offset-past-end", |h| h.offset = Some(57)),
    ]
}
