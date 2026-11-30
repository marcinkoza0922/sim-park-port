//! Little-endian primitives for the save format.

use crate::LoadError;

/// Appends little-endian values to a byte buffer.
#[derive(Debug, Default)]
pub struct Writer {
    buf: Vec<u8>,
}

impl Writer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.buf
    }

    pub fn bytes(&mut self, bytes: &[u8]) {
        self.buf.extend_from_slice(bytes);
    }

    pub fn u8(&mut self, v: u8) {
        self.buf.push(v);
    }

    pub fn bool(&mut self, v: bool) {
        self.u8(u8::from(v));
    }

    pub fn u16(&mut self, v: u16) {
        self.bytes(&v.to_le_bytes());
    }

    pub fn u32(&mut self, v: u32) {
        self.bytes(&v.to_le_bytes());
    }

    pub fn i32(&mut self, v: i32) {
        self.bytes(&v.to_le_bytes());
    }

    pub fn u64(&mut self, v: u64) {
        self.bytes(&v.to_le_bytes());
    }

    /// A float as its IEEE bits (u32).
    pub fn f32(&mut self, v: f32) {
        self.u32(v.to_bits());
    }

    /// A count or length as u32 (saturating; nothing in a park comes close).
    pub fn len(&mut self, n: usize) {
        self.u32(u32::try_from(n).unwrap_or(u32::MAX));
    }

    /// UTF-8 bytes with a u32 length.
    pub fn str(&mut self, s: &str) {
        self.len(s.len());
        self.bytes(s.as_bytes());
    }
}

/// Reads what [`Writer`] wrote; every read fails with [`LoadError::Corrupt`] at the end of
/// the input.
#[derive(Debug)]
pub struct Reader<'a> {
    rest: &'a [u8],
}

fn corrupt(what: impl Into<String>) -> LoadError {
    LoadError::Corrupt(what.into())
}

impl<'a> Reader<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { rest: bytes }
    }

    pub fn is_empty(&self) -> bool {
        self.rest.is_empty()
    }

    pub fn bytes(&mut self, n: usize) -> Result<&'a [u8], LoadError> {
        if n > self.rest.len() {
            return Err(corrupt("truncated"));
        }
        let (head, tail) = self.rest.split_at(n);
        self.rest = tail;
        Ok(head)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], LoadError> {
        self.bytes(N)?.try_into().map_err(|e| corrupt(format!("truncated: {e}")))
    }

    pub fn u8(&mut self) -> Result<u8, LoadError> {
        Ok(u8::from_le_bytes(self.array()?))
    }

    pub fn bool(&mut self) -> Result<bool, LoadError> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            v => Err(corrupt(format!("bad flag {v}"))),
        }
    }

    pub fn u16(&mut self) -> Result<u16, LoadError> {
        Ok(u16::from_le_bytes(self.array()?))
    }

    pub fn u32(&mut self) -> Result<u32, LoadError> {
        Ok(u32::from_le_bytes(self.array()?))
    }

    pub fn i32(&mut self) -> Result<i32, LoadError> {
        Ok(i32::from_le_bytes(self.array()?))
    }

    pub fn u64(&mut self) -> Result<u64, LoadError> {
        Ok(u64::from_le_bytes(self.array()?))
    }

    /// A float written by [`Writer::f32`]; refuses NaN and infinities.
    pub fn f32(&mut self) -> Result<f32, LoadError> {
        let v = f32::from_bits(self.u32()?);
        if v.is_finite() { Ok(v) } else { Err(corrupt(format!("float {v}"))) }
    }

    /// A count written by [`Writer::len`]; refuses counts larger than the remaining bytes
    /// could hold at `min_size` bytes per item.
    pub fn len(&mut self, min_size: usize) -> Result<usize, LoadError> {
        let n = usize::try_from(self.u32()?).map_err(|e| corrupt(format!("count: {e}")))?;
        if n.saturating_mul(min_size.max(1)) > self.rest.len() {
            return Err(corrupt(format!("count {n} exceeds the data")));
        }
        Ok(n)
    }

    pub fn str(&mut self) -> Result<String, LoadError> {
        let n = self.len(1)?;
        String::from_utf8(self.bytes(n)?.to_vec()).map_err(|e| corrupt(format!("name: {e}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_refuses_truncation() {
        let mut w = Writer::new();
        w.u8(7);
        w.bool(true);
        w.u16(0xBEEF);
        w.u32(0xDEAD_BEEF);
        w.i32(-5);
        w.u64(u64::MAX - 1);
        w.f32(0.375);
        w.str("Park é");
        let bytes = w.into_bytes();
        let mut r = Reader::new(&bytes);
        assert_eq!(r.u8().unwrap(), 7);
        assert!(r.bool().unwrap());
        assert_eq!(r.u16().unwrap(), 0xBEEF);
        assert_eq!(r.u32().unwrap(), 0xDEAD_BEEF);
        assert_eq!(r.i32().unwrap(), -5);
        assert_eq!(r.u64().unwrap(), u64::MAX - 1);
        assert_eq!(r.f32().unwrap().to_bits(), 0.375f32.to_bits());
        assert_eq!(r.str().unwrap(), "Park é");
        assert!(r.is_empty());
        r.u8().unwrap_err();
        Reader::new(&[2]).bool().unwrap_err();
        Reader::new(&[0xFF, 0xFF, 0xFF, 0x0F]).len(1).unwrap_err();
        Reader::new(&f32::NAN.to_bits().to_le_bytes()).f32().unwrap_err();
    }
}
