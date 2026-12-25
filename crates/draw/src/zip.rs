//! The little of zip a drawing's file needs: written whole, read whole, with
//! nothing but stored and deflated entries.

use std::io::{self, Read, Write};

fn bad(s: &str) -> io::Error { io::Error::new(io::ErrorKind::InvalidData, s.to_string()) }

#[derive(Default)]
pub struct Writer { out: Vec<u8>, list: Vec<u8>, n: u16, many: bool }
impl Writer {
    /// `pack`: worth deflating (text; not a PNG).
    pub fn add(&mut self, name: &str, data: &[u8], pack: bool) {
        let crc = crc32fast::hash(data);
        let packed = pack.then(|| { let mut e = flate2::write::DeflateEncoder::new(vec![], flate2::Compression::new(6)); e.write_all(data).and_then(|_| e.finish()).ok() }).flatten().filter(|p| p.len() < data.len());
        let (method, body) = match &packed { Some(p) => (8u16, p.as_slice()), None => (0, data) };
        let at = self.out.len() as u32;
        let mut head = vec![];
        // names in UTF-8; 1 January 1980, so the same drawing gives the same bytes
        for v in [20u16, 0x0800, method, 0, 0x21] { head.extend(v.to_le_bytes()); }
        for v in [crc, body.len() as u32, data.len() as u32] { head.extend(v.to_le_bytes()); }
        head.extend((name.len() as u16).to_le_bytes());
        head.extend(0u16.to_le_bytes());
        self.out.extend(b"PK\x03\x04");
        self.out.extend(&head);
        self.out.extend(name.as_bytes());
        self.out.extend(body);
        self.list.extend(b"PK\x01\x02\x14\x00");
        self.list.extend(&head);
        self.list.extend([0; 10]);
        self.list.extend(at.to_le_bytes());
        self.list.extend(name.as_bytes());
        (self.n, self.many) = (self.n.wrapping_add(1), self.many || self.n == u16::MAX || self.out.len() > u32::MAX as usize);
    }
    /// Fails where a zip's numbers end (4 GB, 65,535 files): one written past them can't be read again.
    pub fn end(mut self) -> io::Result<Vec<u8>> {
        if self.many || self.out.len() + self.list.len() + 22 > u32::MAX as usize { return Err(io::Error::other("the drawing is larger than 4 GB")) }
        let at = self.out.len() as u32;
        self.out.extend(&self.list);
        self.out.extend(b"PK\x05\x06\0\0\0\0");
        self.out.extend(self.n.to_le_bytes());
        self.out.extend(self.n.to_le_bytes());
        self.out.extend((self.list.len() as u32).to_le_bytes());
        self.out.extend(at.to_le_bytes());
        self.out.extend([0, 0]);
        Ok(self.out)
    }
}

struct Entry { name: String, raw: Vec<u8>, flags: usize, method: u16, size: usize, packed: usize, at: usize }
pub struct Reader<'a> { data: &'a [u8], list: Vec<Entry> }
fn n16(b: &[u8], i: usize) -> usize { b.get(i..i + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]) as usize) }
fn n32(b: &[u8], i: usize) -> usize { b.get(i..i + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize) }
/// Nothing in a drawing is larger unpacked.
const MOST: usize = 2 << 30;

impl<'a> Reader<'a> {
    pub fn new(data: &'a [u8]) -> io::Result<Reader<'a>> {
        let from = data.len().saturating_sub(65_557);
        let end = from + data[from..].windows(4).rposition(|w| w == b"PK\x05\x06").ok_or_else(|| bad("not a zip"))?;
        let (n, mut at) = (n16(data, end + 10), n32(data, end + 16));
        let mut list = vec![];
        for _ in 0..n {
            if data.get(at..at + 4) != Some(b"PK\x01\x02") { return Err(bad("the zip's list is broken")) }
            let (nl, xl, cl) = (n16(data, at + 28), n16(data, at + 30), n16(data, at + 32));
            let name = data.get(at + 46..at + 46 + nl).ok_or_else(|| bad("the zip's list is cut"))?;
            list.push(Entry { name: String::from_utf8(name.to_vec()).unwrap_or_else(|_| name.iter().map(|c| *c as char).collect()), raw: name.to_vec(), flags: n16(data, at + 8), method: n16(data, at + 10) as u16, packed: n32(data, at + 20), size: n32(data, at + 24), at: n32(data, at + 42) });
            at += 46 + nl + xl + cl;
        }
        Ok(Reader { data, list })
    }
    pub fn has(&self, name: &str) -> bool { self.list.iter().any(|e| e.name == name) }
    pub fn names(&self) -> impl Iterator<Item = &str> { self.list.iter().map(|e| e.name.as_str()) }
    /// Each name as it is found again, its bytes as written, and whether they are said to be UTF-8.
    pub fn raw(&self) -> impl Iterator<Item = (&str, &[u8], bool)> { self.list.iter().map(|e| (e.name.as_str(), e.raw.as_slice(), e.flags & 0x800 != 0)) }
    /// Needs a password.
    pub fn locked(&self) -> bool { self.list.iter().any(|e| e.flags & 1 != 0) }
    pub fn get(&self, name: &str) -> io::Result<Vec<u8>> {
        let e = self.list.iter().find(|e| e.name == name).ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, name.to_string()))?;
        let at = e.at + 30 + n16(self.data, e.at + 26) + n16(self.data, e.at + 28);
        let body = at.checked_add(e.packed).and_then(|to| self.data.get(at..to)).ok_or_else(|| bad("the zip is cut"))?;
        if e.flags & 1 != 0 { return Err(bad("the zip has a password")) }
        match e.method {
            0 => Ok(body.to_vec()),
            8 if e.size <= MOST => { let mut out = Vec::with_capacity(e.size.min(1 << 26)); flate2::read::DeflateDecoder::new(body).take(MOST as u64).read_to_end(&mut out)?; if out.len() == e.size { Ok(out) } else { Err(bad("a file in the zip is broken")) } }
            _ => Err(bad("the zip is packed in a way this doesn't read")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_goes_in_comes_out() {
        let mut w = Writer::default();
        w.add("mimetype", b"image/openraster", false);
        w.add("klas\u{f6}r/yaz\u{131}.txt", "tekrar ".repeat(100).as_bytes(), true);
        w.add("bos", b"", true);
        let z = w.end().unwrap();
        assert_eq!(&z[30..38], b"mimetype");
        let r = Reader::new(&z).unwrap();
        assert_eq!(r.names().count(), 3);
        assert_eq!(r.get("mimetype").unwrap(), b"image/openraster");
        assert_eq!(r.get("klas\u{f6}r/yaz\u{131}.txt").unwrap().len(), 700);
        assert!(r.get("bos").unwrap().is_empty() && r.get("yok").is_err());
        assert!(z.len() < 500);
        for cut in [10, 60, z.len() - 5] { let _ = Reader::new(&z[..cut]).map(|r| r.get("mimetype")); }
    }
}
