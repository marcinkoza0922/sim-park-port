use super::*;

fn put_u16(buf: &mut Vec<u8>, v: u16) {
    buf.extend_from_slice(&v.to_le_bytes());
}

fn put_u32(buf: &mut Vec<u8>, v: u32) {
    buf.extend_from_slice(&v.to_le_bytes());
}

fn put_i32(buf: &mut Vec<u8>, v: i32) {
    buf.extend_from_slice(&v.to_le_bytes());
}

/// Builds a 2×2 1-bpp monochrome cursor DIB covering all four `(XOR, AND)` pixel states:
/// - top-left `(0, 0)`: XOR=0, AND=1 -> transparent
/// - top-right `(1, 0)`: XOR=0, AND=0 -> black opaque
/// - bottom-left `(0, 1)`: XOR=1, AND=0 -> white opaque
/// - bottom-right `(1, 1)`: XOR=1, AND=1 -> inverted (mapped to white opaque)
fn sample_mono_cursor_dib(hotspot_x: u16, hotspot_y: u16) -> Vec<u8> {
    let mut b = Vec::new();
    put_u16(&mut b, hotspot_x);
    put_u16(&mut b, hotspot_y);
    // BITMAPINFOHEADER (40 bytes)
    put_u32(&mut b, 40);
    put_i32(&mut b, 2); // width
    put_i32(&mut b, 4); // height * 2
    put_u16(&mut b, 1); // planes
    put_u16(&mut b, 1); // bit count
    put_u32(&mut b, 0); // BI_RGB
    put_u32(&mut b, 0);
    put_i32(&mut b, 0);
    put_i32(&mut b, 0);
    put_u32(&mut b, 0); // clr_used = default (2)
    put_u32(&mut b, 0);
    // Palette: 0 = black, 1 = white (BGRX)
    b.extend_from_slice(&[0, 0, 0, 0, 255, 255, 255, 0]);
    // XOR mask (bottom-up, 4 bytes per row):
    // bottom row (y=1): x=0 -> 1, x=1 -> 1 => 0b1100_0000 = 0xC0
    // top row (y=0):    x=0 -> 0, x=1 -> 0 => 0b0000_0000 = 0x00
    b.extend_from_slice(&[0xC0, 0, 0, 0, 0x00, 0, 0, 0]);
    // AND mask (bottom-up, 4 bytes per row):
    // bottom row (y=1): x=0 -> 0, x=1 -> 1 => 0b0100_0000 = 0x40
    // top row (y=0):    x=0 -> 1, x=1 -> 0 => 0b1000_0000 = 0x80
    b.extend_from_slice(&[0x40, 0, 0, 0, 0x80, 0, 0, 0]);
    b
}

/// Builds a `RT_GROUP_CURSOR` payload pointing to one or more `(w, h, bpp, cursor_id)` entries.
fn build_group_payload(entries: &[(u16, u16, u16, u16)]) -> Vec<u8> {
    let mut b = Vec::new();
    put_u16(&mut b, 0); // reserved
    put_u16(&mut b, 2); // cursor
    put_u16(&mut b, u16::try_from(entries.len()).unwrap());
    for &(w, h, bpp, id) in entries {
        put_u16(&mut b, w);
        put_u16(&mut b, h * 2);
        put_u16(&mut b, 1); // planes
        put_u16(&mut b, bpp);
        put_u32(&mut b, 0); // bytes in res
        put_u16(&mut b, id);
    }
    b
}

/// Builds a minimal PE32 or PE32+ executable with a single `.rsrc` section containing the given
/// `(RT_CURSOR id, payload)` and `(RT_GROUP_CURSOR id, payload)` entries.
fn build_minimal_pe(
    pe32_plus: bool,
    cursors: &[(u16, Vec<u8>)],
    groups: &[(u16, Vec<u8>)],
) -> Vec<u8> {
    const RSRC_RVA: u32 = 0x1000;
    let rsrc = build_rsrc_section(RSRC_RVA, cursors, groups);
    build_pe_with_rsrc(pe32_plus, RSRC_RVA, &rsrc)
}

fn build_pe_with_rsrc(pe32_plus: bool, rsrc_rva: u32, rsrc: &[u8]) -> Vec<u8> {
    let mut pe = vec![0u8; 0x40];
    pe[0..2].copy_from_slice(b"MZ");
    let pe_off: u32 = 0x40;
    pe[0x3C..0x40].copy_from_slice(&pe_off.to_le_bytes());

    pe.extend_from_slice(b"PE\0\0");
    // COFF header (20 bytes)
    put_u16(&mut pe, if pe32_plus { 0x8664 } else { 0x014C }); // machine
    put_u16(&mut pe, 1); // 1 section
    put_u32(&mut pe, 0);
    put_u32(&mut pe, 0);
    put_u32(&mut pe, 0);
    let opt_len: u16 = if pe32_plus { 112 + 16 * 8 } else { 96 + 16 * 8 };
    put_u16(&mut pe, opt_len);
    put_u16(&mut pe, 0x0002); // executable image

    // Optional header
    let mut opt = vec![0u8; usize::from(opt_len)];
    let magic: u16 = if pe32_plus { PE32_PLUS_MAGIC } else { PE32_MAGIC };
    opt[0..2].copy_from_slice(&magic.to_le_bytes());
    let (count_off, dd_off) = if pe32_plus { (108, 112) } else { (92, 96) };
    opt[count_off..count_off + 4].copy_from_slice(&16u32.to_le_bytes());
    let rsrc_entry = dd_off + RESOURCE_DATA_DIR_INDEX * 8;
    opt[rsrc_entry..rsrc_entry + 4].copy_from_slice(&rsrc_rva.to_le_bytes());
    let rsrc_len = u32::try_from(rsrc.len()).unwrap();
    opt[rsrc_entry + 4..rsrc_entry + 8].copy_from_slice(&rsrc_len.to_le_bytes());
    pe.extend_from_slice(&opt);

    // Section header (40 bytes)
    let raw_ptr = u32::try_from(pe.len() + 40).unwrap();
    pe.extend_from_slice(b".rsrc\0\0\0");
    put_u32(&mut pe, rsrc_len); // virtual size
    put_u32(&mut pe, rsrc_rva); // virtual address
    put_u32(&mut pe, rsrc_len); // size of raw data
    put_u32(&mut pe, raw_ptr); // pointer to raw data
    pe.extend_from_slice(&[0u8; 16]);

    pe.extend_from_slice(rsrc);
    pe
}

fn write_dir_header(buf: &mut Vec<u8>, num_id: u16) {
    put_u32(buf, 0); // characteristics
    put_u32(buf, 0); // timestamp
    put_u16(buf, 0); // major
    put_u16(buf, 0); // minor
    put_u16(buf, 0); // named
    put_u16(buf, num_id); // id
}

type ResEntry = (u16, Vec<u8>);

fn build_rsrc_section(rsrc_rva: u32, cursors: &[ResEntry], groups: &[ResEntry]) -> Vec<u8> {
    let mut types: Vec<(u32, &[ResEntry])> = Vec::new();
    if !cursors.is_empty() {
        types.push((RT_CURSOR, cursors));
    }
    if !groups.is_empty() {
        types.push((RT_GROUP_CURSOR, groups));
    }

    // Reserve root directory
    let mut buf = Vec::new();
    write_dir_header(&mut buf, u16::try_from(types.len()).unwrap());
    let root_entries_pos = buf.len();
    for &(tid, _) in &types {
        put_u32(&mut buf, tid);
        put_u32(&mut buf, 0); // patched below
    }

    let mut data_entry_patches: Vec<(usize, &[u8])> = Vec::new();

    for (i, &(_, items)) in types.iter().enumerate() {
        let type_dir_off = u32::try_from(buf.len()).unwrap();
        let patch_at = root_entries_pos + i * 8 + 4;
        buf[patch_at..patch_at + 4].copy_from_slice(&(type_dir_off | DIR_FLAG).to_le_bytes());

        write_dir_header(&mut buf, u16::try_from(items.len()).unwrap());
        let id_entries_pos = buf.len();
        for &(res_id, _) in items {
            put_u32(&mut buf, u32::from(res_id));
            put_u32(&mut buf, 0); // patched below
        }

        for (j, (_, payload)) in items.iter().enumerate() {
            let lang_dir_off = u32::try_from(buf.len()).unwrap();
            let id_patch = id_entries_pos + j * 8 + 4;
            buf[id_patch..id_patch + 4].copy_from_slice(&(lang_dir_off | DIR_FLAG).to_le_bytes());

            // Language directory with 1 entry (0x0409)
            write_dir_header(&mut buf, 1);
            put_u32(&mut buf, 0x0409);
            let data_entry_off = u32::try_from(buf.len() + 4).unwrap();
            put_u32(&mut buf, data_entry_off);

            // IMAGE_RESOURCE_DATA_ENTRY (16 bytes)
            let data_entry_pos = buf.len();
            put_u32(&mut buf, 0); // RVA patched below
            put_u32(&mut buf, u32::try_from(payload.len()).unwrap());
            put_u32(&mut buf, 0);
            put_u32(&mut buf, 0);
            data_entry_patches.push((data_entry_pos, payload.as_slice()));
        }
    }

    for (entry_pos, payload) in data_entry_patches {
        let payload_off = u32::try_from(buf.len()).unwrap();
        let payload_rva = rsrc_rva + payload_off;
        buf[entry_pos..entry_pos + 4].copy_from_slice(&payload_rva.to_le_bytes());
        buf.extend_from_slice(payload);
    }

    buf
}

#[test]
fn parses_pe32_and_pe32_plus_monochrome_cursors() {
    let dib = sample_mono_cursor_dib(0, 1);
    let grp = build_group_payload(&[(2, 2, 1, 5)]);
    for pe32_plus in [false, true] {
        let pe = build_minimal_pe(pe32_plus, &[(5, dib.clone())], &[(30, grp.clone())]);
        let map = parse_cursors(&pe).unwrap();
        assert_eq!(map.len(), 1);
        let cur = &map[&30];
        assert_eq!((cur.width, cur.height, cur.hotspot_x, cur.hotspot_y), (2, 2, 0, 1));
        assert_eq!(
            cur.rgba,
            vec![
                0, 0, 0, 0, // (0,0): XOR=0, AND=1 -> transparent
                0, 0, 0, 255, // (1,0): XOR=0, AND=0 -> black
                255, 255, 255, 255, // (0,1): XOR=1, AND=0 -> white
                255, 255, 255, 255, // (1,1): XOR=1, AND=1 -> inverted -> white
            ]
        );
    }
}

#[test]
fn decodes_indexed_24bpp_and_32bpp_cursors() {
    // 4-bpp 2×1: left pixel palette[1] opaque, right pixel transparent (AND=1)
    let mut b4 = Vec::new();
    put_u16(&mut b4, 1);
    put_u16(&mut b4, 0);
    put_u32(&mut b4, 40);
    put_i32(&mut b4, 2);
    put_i32(&mut b4, 2);
    put_u16(&mut b4, 1);
    put_u16(&mut b4, 4);
    put_u32(&mut b4, 0);
    put_u32(&mut b4, 0);
    put_i32(&mut b4, 0);
    put_i32(&mut b4, 0);
    put_u32(&mut b4, 2); // 2 palette entries
    put_u32(&mut b4, 0);
    b4.extend_from_slice(&[0, 0, 0, 0, 10, 20, 30, 0]); // pal[1] = RGB(30,20,10)
    b4.extend_from_slice(&[0x10, 0, 0, 0]); // XOR: left=1, right=0
    b4.extend_from_slice(&[0x40, 0, 0, 0]); // AND: left=0, right=1
    let c4 = decode_cursor_dib(&b4).unwrap();
    assert_eq!(c4.rgba, vec![30, 20, 10, 255, 0, 0, 0, 0]);

    // 8-bpp 2×1
    let mut b8 = Vec::new();
    put_u16(&mut b8, 0);
    put_u16(&mut b8, 0);
    put_u32(&mut b8, 40);
    put_i32(&mut b8, 2);
    put_i32(&mut b8, 2);
    put_u16(&mut b8, 1);
    put_u16(&mut b8, 8);
    put_u32(&mut b8, 0);
    put_u32(&mut b8, 0);
    put_i32(&mut b8, 0);
    put_i32(&mut b8, 0);
    put_u32(&mut b8, 2);
    put_u32(&mut b8, 0);
    b8.extend_from_slice(&[1, 2, 3, 0, 4, 5, 6, 0]);
    b8.extend_from_slice(&[0, 1, 0, 0]);
    b8.extend_from_slice(&[0x80, 0, 0, 0]); // left transparent, right opaque
    let c8 = decode_cursor_dib(&b8).unwrap();
    assert_eq!(c8.rgba, vec![0, 0, 0, 0, 6, 5, 4, 255]);

    // 24-bpp 1×1
    let mut b24 = Vec::new();
    put_u16(&mut b24, 0);
    put_u16(&mut b24, 0);
    put_u32(&mut b24, 40);
    put_i32(&mut b24, 1);
    put_i32(&mut b24, 2);
    put_u16(&mut b24, 1);
    put_u16(&mut b24, 24);
    put_u32(&mut b24, 0);
    put_u32(&mut b24, 0);
    put_i32(&mut b24, 0);
    put_i32(&mut b24, 0);
    put_u32(&mut b24, 0);
    put_u32(&mut b24, 0);
    b24.extend_from_slice(&[50, 100, 150, 0]); // BGR + pad
    b24.extend_from_slice(&[0, 0, 0, 0]); // AND = 0 (opaque)
    let c24 = decode_cursor_dib(&b24).unwrap();
    assert_eq!(c24.rgba, vec![150, 100, 50, 255]);

    // 32-bpp BGRA with explicit alpha
    let mut b32 = Vec::new();
    put_u16(&mut b32, 0);
    put_u16(&mut b32, 0);
    put_u32(&mut b32, 40);
    put_i32(&mut b32, 1);
    put_i32(&mut b32, 2);
    put_u16(&mut b32, 1);
    put_u16(&mut b32, 32);
    put_u32(&mut b32, 0);
    put_u32(&mut b32, 0);
    put_i32(&mut b32, 0);
    put_i32(&mut b32, 0);
    put_u32(&mut b32, 0);
    put_u32(&mut b32, 0);
    b32.extend_from_slice(&[10, 20, 30, 128]); // BGRA
    b32.extend_from_slice(&[0x80, 0, 0, 0]); // AND ignored when alpha != 0
    let c32 = decode_cursor_dib(&b32).unwrap();
    assert_eq!(c32.rgba, vec![30, 20, 10, 128]);
}

#[test]
fn empty_pe_without_cursors_returns_empty_map() {
    let pe = build_minimal_pe(false, &[], &[]);
    assert!(parse_cursors(&pe).unwrap().is_empty());
}

#[test]
fn rejects_corrupt_and_truncated_headers() {
    parse_cursors(b"").unwrap_err();
    parse_cursors(b"NOT_A_PE").unwrap_err();

    let valid = build_minimal_pe(
        false,
        &[(5, sample_mono_cursor_dib(0, 1))],
        &[(30, build_group_payload(&[(2, 2, 1, 5)]))],
    );
    // Corrupt PE signature
    let mut bad_sig = valid.clone();
    bad_sig[0x40] = b'X';
    parse_cursors(&bad_sig).unwrap_err();

    // Corrupt optional header magic
    let mut bad_magic = valid.clone();
    bad_magic[0x40 + 24] = 0xFF;
    parse_cursors(&bad_magic).unwrap_err();

    // Every strict truncation of a cursor-bearing PE must error (never panic)
    for len in 0..valid.len() {
        parse_cursors(&valid[..len]).unwrap_err();
    }
}

#[test]
fn rejects_cyclic_resource_directories() {
    // Type 12 entry points back to root offset 0 with DIR_FLAG set
    let mut rsrc = Vec::new();
    write_dir_header(&mut rsrc, 1);
    put_u32(&mut rsrc, RT_GROUP_CURSOR);
    put_u32(&mut rsrc, DIR_FLAG); // offset 0 -> cycle!
    let pe = build_pe_with_rsrc(false, 0x1000, &rsrc);
    parse_cursors(&pe).unwrap_err();

    // Level-2 directory points back to itself
    let mut rsrc2 = Vec::new();
    write_dir_header(&mut rsrc2, 1);
    put_u32(&mut rsrc2, RT_GROUP_CURSOR);
    let level2_off = 0x18u32;
    put_u32(&mut rsrc2, level2_off | DIR_FLAG);
    write_dir_header(&mut rsrc2, 1);
    put_u32(&mut rsrc2, 30);
    put_u32(&mut rsrc2, level2_off | DIR_FLAG); // self-cycle!
    let pe2 = build_pe_with_rsrc(false, 0x1000, &rsrc2);
    parse_cursors(&pe2).unwrap_err();

    // Level-3 language entry is a subdirectory instead of a data leaf
    let mut rsrc3 = Vec::new();
    write_dir_header(&mut rsrc3, 1);
    put_u32(&mut rsrc3, RT_GROUP_CURSOR);
    put_u32(&mut rsrc3, 0x18 | DIR_FLAG);
    write_dir_header(&mut rsrc3, 1);
    put_u32(&mut rsrc3, 30);
    put_u32(&mut rsrc3, 0x30 | DIR_FLAG);
    write_dir_header(&mut rsrc3, 1);
    put_u32(&mut rsrc3, 0x0409);
    put_u32(&mut rsrc3, 0x18 | DIR_FLAG); // cycle at level 3!
    let pe3 = build_pe_with_rsrc(false, 0x1000, &rsrc3);
    parse_cursors(&pe3).unwrap_err();
}

#[test]
fn rejects_out_of_bounds_rvas() {
    // Resource directory RVA outside any section
    let mut pe = build_minimal_pe(false, &[], &[]);
    let dd_rsrc = 0x40 + 24 + 96 + RESOURCE_DATA_DIR_INDEX * 8;
    pe[dd_rsrc..dd_rsrc + 4].copy_from_slice(&0x9999_0000u32.to_le_bytes());
    pe[dd_rsrc + 4..dd_rsrc + 8].copy_from_slice(&64u32.to_le_bytes());
    parse_cursors(&pe).unwrap_err();

    // Data entry RVA outside section
    let mut rsrc = Vec::new();
    write_dir_header(&mut rsrc, 1);
    put_u32(&mut rsrc, RT_CURSOR);
    put_u32(&mut rsrc, 0x18 | DIR_FLAG);
    write_dir_header(&mut rsrc, 1);
    put_u32(&mut rsrc, 5);
    put_u32(&mut rsrc, 0x30 | DIR_FLAG);
    write_dir_header(&mut rsrc, 1);
    put_u32(&mut rsrc, 0x0409);
    put_u32(&mut rsrc, 0x48); // data entry at offset 72
    put_u32(&mut rsrc, 0xDEAD_0000); // bad RVA
    put_u32(&mut rsrc, 32);
    put_u32(&mut rsrc, 0);
    put_u32(&mut rsrc, 0);
    let pe2 = build_pe_with_rsrc(false, 0x1000, &rsrc);
    parse_cursors(&pe2).unwrap_err();
}
