//! Windows PE32/PE32+ resource cursor parser (`RT_GROUP_CURSOR` / `RT_CURSOR`).
//!
//! Extracts graphical cursor assets from the `.rsrc` resource directory of a Windows PE
//! executable (such as `SIMPARK.EXE`) using safe, explicit little-endian reads. Spec:
//! `docs/formats/pe-cursor.md`.

mod dib;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::reader::{Reader, to_usize};
use crate::{Error, Result};

pub use dib::decode_cursor_dib;

const WHAT: &str = "PE cursor";

/// Largest cursor dimension (width or height) accepted, matching the Windows cursor limit.
pub const MAX_CURSOR_SIDE: u16 = 256;

const PE32_MAGIC: u16 = 0x010B;
const PE32_PLUS_MAGIC: u16 = 0x020B;
const RESOURCE_DATA_DIR_INDEX: usize = 2;
const RT_CURSOR: u32 = 1;
const RT_GROUP_CURSOR: u32 = 12;
const DIR_FLAG: u32 = 0x8000_0000;
const OFFSET_MASK: u32 = 0x7FFF_FFFF;

/// A decoded cursor image in top-down RGBA8 format.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CursorImage {
    pub width: u16,
    pub height: u16,
    pub hotspot_x: u16,
    pub hotspot_y: u16,
    /// Row-major RGBA8 pixels, top row first (`width * height * 4` bytes).
    pub rgba: Vec<u8>,
}

/// Reads a PE executable from `path` and extracts all integer-ID cursor groups.
pub fn open(path: &Path) -> Result<BTreeMap<u16, CursorImage>> {
    let bytes = fs::read(path).map_err(|source| Error::Io { path: path.to_path_buf(), source })?;
    parse_cursors(&bytes)
}

/// Parses a PE32 or PE32+ executable and extracts all integer-ID `RT_GROUP_CURSOR` resources
/// as decoded [`CursorImage`]s keyed by group resource ID.
///
/// A valid PE binary with no resource directory or no cursor resources yields an empty map.
pub fn parse_cursors(pe: &[u8]) -> Result<BTreeMap<u16, CursorImage>> {
    let header = parse_pe_header(pe)?;
    let Some((rsrc_rva, rsrc_size)) = header.resource_dir else {
        return Ok(BTreeMap::new());
    };
    if rsrc_rva == 0 || rsrc_size == 0 {
        return Ok(BTreeMap::new());
    }
    let rsrc = rva_slice(pe, &header.sections, rsrc_rva, rsrc_size)
        .ok_or_else(|| Error::invalid(WHAT, "resource directory RVA is out of bounds"))?;

    let mut raw_cursors: BTreeMap<u16, &[u8]> = BTreeMap::new();
    let mut raw_groups: BTreeMap<u16, &[u8]> = BTreeMap::new();

    for entry in read_dir_entries(rsrc, 0)? {
        if entry.is_named() {
            continue;
        }
        let target_map = match entry.id() {
            RT_CURSOR => &mut raw_cursors,
            RT_GROUP_CURSOR => &mut raw_groups,
            _ => continue,
        };
        if !entry.is_subdir() {
            return Err(Error::invalid(WHAT, "top-level resource entry is not a directory"));
        }
        let type_dir_off = entry.offset();
        if type_dir_off == 0 {
            return Err(Error::invalid(WHAT, "cyclic resource directory"));
        }
        collect_type_resources(pe, &header.sections, rsrc, type_dir_off, target_map)?;
    }

    let mut cursors = BTreeMap::new();
    for (group_id, group_bytes) in raw_groups {
        let image = decode_group(group_id, group_bytes, &raw_cursors)?;
        cursors.insert(group_id, image);
    }
    Ok(cursors)
}

#[derive(Debug, Clone, Copy)]
struct Section {
    virtual_address: u32,
    size_of_raw_data: u32,
    pointer_to_raw_data: u32,
}

#[derive(Debug)]
struct PeHeader {
    resource_dir: Option<(u32, u32)>,
    sections: Vec<Section>,
}

fn parse_pe_header(pe: &[u8]) -> Result<PeHeader> {
    if pe.len() < 0x40 {
        return Err(Error::Truncated { what: WHAT, offset: pe.len(), needed: 0x40 - pe.len() });
    }
    if pe.get(0..2) != Some(b"MZ") {
        return Err(Error::invalid(WHAT, "missing MZ signature"));
    }
    let mut lfanew_reader = Reader::new(pe.get(0x3C..0x40).unwrap_or(&[]), WHAT);
    let pe_off = to_usize(lfanew_reader.u32()?);
    let pe_slice = pe
        .get(pe_off..)
        .ok_or_else(|| Error::invalid(WHAT, format!("invalid e_lfanew {pe_off}")))?;

    let mut r = Reader::new(pe_slice, WHAT);
    if r.bytes(4)? != b"PE\0\0" {
        return Err(r.error("missing PE signature"));
    }
    // COFF file header (20 bytes).
    let _machine = r.u16()?;
    let number_of_sections = usize::from(r.u16()?);
    let _timestamp = r.u32()?;
    let _symtab_ptr = r.u32()?;
    let _num_symbols = r.u32()?;
    let size_of_optional_header = usize::from(r.u16()?);
    let _characteristics = r.u16()?;

    let opt_bytes = r.bytes(size_of_optional_header)?;
    let resource_dir = parse_optional_header(opt_bytes)?;

    let mut sections = Vec::with_capacity(number_of_sections.min(1024));
    for _ in 0..number_of_sections {
        let _name = r.bytes(8)?;
        let _virtual_size = r.u32()?;
        let virtual_address = r.u32()?;
        let size_of_raw_data = r.u32()?;
        let pointer_to_raw_data = r.u32()?;
        let _rest = r.bytes(16)?;
        sections.push(Section { virtual_address, size_of_raw_data, pointer_to_raw_data });
    }

    Ok(PeHeader { resource_dir, sections })
}

fn parse_optional_header(opt: &[u8]) -> Result<Option<(u32, u32)>> {
    if opt.is_empty() {
        return Ok(None);
    }
    let mut r = Reader::new(opt, WHAT);
    let magic = r.u16()?;
    let (count_off, dd_off) = match magic {
        PE32_MAGIC => (92usize, 96usize),
        PE32_PLUS_MAGIC => (108usize, 112usize),
        other => return Err(r.error(format!("unsupported optional header magic 0x{other:04X}"))),
    };
    if opt.len() < dd_off {
        return Ok(None);
    }
    let count_slice = opt
        .get(count_off..count_off + 4)
        .ok_or_else(|| Error::invalid(WHAT, "optional header truncated before data directories"))?;
    let num_rva_and_sizes = Reader::new(count_slice, WHAT).u32()?;
    if to_usize(num_rva_and_sizes) <= RESOURCE_DATA_DIR_INDEX {
        return Ok(None);
    }
    let entry_off = dd_off + RESOURCE_DATA_DIR_INDEX * 8;
    let Some(entry_slice) = opt.get(entry_off..entry_off + 8) else {
        return Err(Error::invalid(WHAT, "optional header truncated inside data directories"));
    };
    let mut dr = Reader::new(entry_slice, WHAT);
    let rva = dr.u32()?;
    let size = dr.u32()?;
    Ok(Some((rva, size)))
}

fn rva_slice<'a>(pe: &'a [u8], sections: &[Section], rva: u32, size: u32) -> Option<&'a [u8]> {
    let len = to_usize(size);
    for sec in sections {
        let Some(rel) = rva.checked_sub(sec.virtual_address) else { continue };
        let Some(end_in_sec) = rel.checked_add(size) else { continue };
        if end_in_sec <= sec.size_of_raw_data {
            let file_off = to_usize(sec.pointer_to_raw_data.checked_add(rel)?);
            let file_end = file_off.checked_add(len)?;
            return pe.get(file_off..file_end);
        }
    }
    None
}

#[derive(Debug, Clone, Copy)]
struct DirEntry {
    name_or_id: u32,
    offset_to_data: u32,
}

impl DirEntry {
    fn is_named(self) -> bool {
        self.name_or_id & DIR_FLAG != 0
    }

    fn id(self) -> u32 {
        self.name_or_id
    }

    fn is_subdir(self) -> bool {
        self.offset_to_data & DIR_FLAG != 0
    }

    fn offset(self) -> usize {
        to_usize(self.offset_to_data & OFFSET_MASK)
    }
}

fn read_dir_entries(rsrc: &[u8], dir_off: usize) -> Result<Vec<DirEntry>> {
    let slice = rsrc.get(dir_off..).ok_or_else(|| {
        Error::invalid(WHAT, format!("resource directory offset {dir_off} out of bounds"))
    })?;
    let mut r = Reader::new(slice, WHAT);
    let _characteristics = r.u32()?;
    let _timestamp = r.u32()?;
    let _major = r.u16()?;
    let _minor = r.u16()?;
    let num_named = usize::from(r.u16()?);
    let num_id = usize::from(r.u16()?);
    let count = num_named + num_id;
    let max_possible = r.remaining() / 8;
    if count > max_possible {
        return Err(Error::Truncated {
            what: WHAT,
            offset: dir_off + r.pos(),
            needed: (count - max_possible) * 8,
        });
    }
    let mut entries = Vec::with_capacity(count);
    for _ in 0..count {
        let name_or_id = r.u32()?;
        let offset_to_data = r.u32()?;
        entries.push(DirEntry { name_or_id, offset_to_data });
    }
    Ok(entries)
}

fn collect_type_resources<'a>(
    pe: &'a [u8],
    sections: &[Section],
    rsrc: &'a [u8],
    type_dir_off: usize,
    out: &mut BTreeMap<u16, &'a [u8]>,
) -> Result<()> {
    for id_entry in read_dir_entries(rsrc, type_dir_off)? {
        if id_entry.is_named() {
            continue;
        }
        let Ok(res_id) = u16::try_from(id_entry.id()) else {
            return Err(Error::invalid(
                WHAT,
                format!("resource ID {} does not fit in u16", id_entry.id()),
            ));
        };
        if !id_entry.is_subdir() {
            return Err(Error::invalid(WHAT, "resource ID entry is not a language directory"));
        }
        let lang_dir_off = id_entry.offset();
        if lang_dir_off == 0 || lang_dir_off == type_dir_off {
            return Err(Error::invalid(WHAT, "cyclic resource directory"));
        }
        let lang_entries = read_dir_entries(rsrc, lang_dir_off)?;
        let Some(first_lang) = lang_entries.first() else { continue };
        if first_lang.is_subdir() {
            return Err(Error::invalid(WHAT, "cyclic or overly deep resource directory"));
        }
        let data_entry_off = first_lang.offset();
        let data_entry_slice = rsrc.get(data_entry_off..).ok_or_else(|| {
            Error::invalid(
                WHAT,
                format!("resource data entry offset {data_entry_off} out of bounds"),
            )
        })?;
        let mut r = Reader::new(data_entry_slice, WHAT);
        let data_rva = r.u32()?;
        let data_size = r.u32()?;
        let _code_page = r.u32()?;
        let _reserved = r.u32()?;
        let payload = rva_slice(pe, sections, data_rva, data_size).ok_or_else(|| {
            Error::invalid(
                WHAT,
                format!("resource data RVA 0x{data_rva:X} ({data_size} bytes) is out of bounds"),
            )
        })?;
        out.entry(res_id).or_insert(payload);
    }
    Ok(())
}

fn decode_group(
    group_id: u16,
    group_bytes: &[u8],
    raw_cursors: &BTreeMap<u16, &[u8]>,
) -> Result<CursorImage> {
    let mut r = Reader::new(group_bytes, WHAT);
    let reserved = r.u16()?;
    let res_type = r.u16()?;
    let count = usize::from(r.u16()?);
    if reserved != 0 || res_type != 2 {
        return Err(r.error(format!(
            "group cursor {group_id}: invalid header (reserved={reserved}, type={res_type})"
        )));
    }
    if count == 0 {
        return Err(r.error(format!("group cursor {group_id}: empty group")));
    }

    // Read all entries and pick the highest bit-depth (then largest area) entry.
    let mut best: Option<(u16, u32, u16)> = None;
    for _ in 0..count {
        let width = r.u16()?;
        let height = r.u16()?;
        let _planes = r.u16()?;
        let bit_count = r.u16()?;
        let _bytes_in_res = r.u32()?;
        let cursor_id = r.u16()?;
        let area = u32::from(width) * u32::from(height);
        if best.is_none_or(|(b_bpp, b_area, _)| (bit_count, area) > (b_bpp, b_area)) {
            best = Some((bit_count, area, cursor_id));
        }
    }
    let Some((_, _, cursor_id)) = best else {
        return Err(Error::invalid(WHAT, format!("group cursor {group_id}: empty group")));
    };
    let payload = raw_cursors.get(&cursor_id).ok_or_else(|| {
        Error::invalid(
            WHAT,
            format!("group cursor {group_id} references missing RT_CURSOR {cursor_id}"),
        )
    })?;
    decode_cursor_dib(payload)
}
