//! PE cursor seeds (`docs/formats/pe-cursor.md`): minimal PE32 and PE32+ executables with
//! monochrome and RGBA cursors, empty resource tables, cyclic directories, and out-of-bounds
//! RVAs.

use park_formats::pe_cursor;

use super::{Bytes, Seed, len32, put_u32};

const PE32_MAGIC: u16 = 0x010B;
const PE32_PLUS_MAGIC: u16 = 0x020B;
const RT_CURSOR: u32 = 1;
const RT_GROUP_CURSOR: u32 = 12;
const DIR_FLAG: u32 = 0x8000_0000;
const RSRC_RVA: u32 = 0x1000;

pub fn accepts(data: &[u8]) -> bool {
    pe_cursor::parse_cursors(data).is_ok()
}

fn mono_dib() -> Vec<u8> {
    let mut b = Bytes::new();
    b.u16(0)
        .u16(1)
        .u32(40)
        .u32(2)
        .u32(4)
        .u16(1)
        .u16(1)
        .u32(0)
        .u32(0)
        .u32(0)
        .u32(0)
        .u32(0)
        .u32(0)
        .raw(&[0, 0, 0, 0, 255, 255, 255, 0])
        .raw(&[0xC0, 0, 0, 0, 0x00, 0, 0, 0])
        .raw(&[0x40, 0, 0, 0, 0x80, 0, 0, 0]);
    b.into_vec()
}

fn rgba_dib() -> Vec<u8> {
    let mut b = Bytes::new();
    b.u16(0)
        .u16(0)
        .u32(40)
        .u32(1)
        .u32(2)
        .u16(1)
        .u16(32)
        .u32(0)
        .u32(0)
        .u32(0)
        .u32(0)
        .u32(0)
        .u32(0)
        .raw(&[10, 20, 30, 200])
        .raw(&[0, 0, 0, 0]);
    b.into_vec()
}

fn group(w: u16, h: u16, bpp: u16, id: u16) -> Vec<u8> {
    let mut b = Bytes::new();
    b.u16(0).u16(2).u16(1).u16(w).u16(h * 2).u16(1).u16(bpp).u32(0).u16(id);
    b.into_vec()
}

fn write_dir(b: &mut Bytes, num_id: u16) {
    b.u32(0).u32(0).u16(0).u16(0).u16(0).u16(num_id);
}

type ResEntry = (u16, Vec<u8>);

fn build_rsrc(cursors: &[ResEntry], groups: &[ResEntry]) -> Vec<u8> {
    let mut types: Vec<(u32, &[ResEntry])> = Vec::new();
    if !cursors.is_empty() {
        types.push((RT_CURSOR, cursors));
    }
    if !groups.is_empty() {
        types.push((RT_GROUP_CURSOR, groups));
    }

    let mut b = Bytes::new();
    write_dir(&mut b, u16::try_from(types.len()).unwrap_or(0));
    let root_pos = b.0.len();
    for &(tid, _) in &types {
        b.u32(tid).u32(0);
    }

    let mut data_patches: Vec<(usize, &[u8])> = Vec::new();
    for (i, &(_, items)) in types.iter().enumerate() {
        let type_off = len32(b.0.len());
        put_u32(&mut b.0, root_pos + i * 8 + 4, type_off | DIR_FLAG);
        write_dir(&mut b, u16::try_from(items.len()).unwrap_or(0));
        let id_pos = b.0.len();
        for &(id, _) in items {
            b.u32(u32::from(id)).u32(0);
        }
        for (j, (_, payload)) in items.iter().enumerate() {
            let lang_off = len32(b.0.len());
            put_u32(&mut b.0, id_pos + j * 8 + 4, lang_off | DIR_FLAG);
            write_dir(&mut b, 1);
            b.u32(0x0409);
            let data_off = len32(b.0.len() + 4);
            b.u32(data_off);
            let entry_pos = b.0.len();
            b.u32(0).u32(len32(payload.len())).u32(0).u32(0);
            data_patches.push((entry_pos, payload.as_slice()));
        }
    }
    for (pos, payload) in data_patches {
        let off = len32(b.0.len());
        put_u32(&mut b.0, pos, RSRC_RVA + off);
        b.raw(payload);
    }
    b.into_vec()
}

fn build_pe(pe32_plus: bool, rsrc_rva: u32, rsrc: &[u8]) -> Vec<u8> {
    let mut pe = vec![0u8; 0x40];
    pe[0..2].copy_from_slice(b"MZ");
    put_u32(&mut pe, 0x3C, 0x40);

    let mut b = Bytes(pe);
    b.raw(b"PE\0\0");
    let opt_len: u16 = if pe32_plus { 112 + 16 * 8 } else { 96 + 16 * 8 };
    b.u16(if pe32_plus { 0x8664 } else { 0x014C })
        .u16(1)
        .u32(0)
        .u32(0)
        .u32(0)
        .u16(opt_len)
        .u16(2);

    let opt_start = b.0.len();
    b.raw(&vec![0u8; usize::from(opt_len)]);
    let magic = if pe32_plus { PE32_PLUS_MAGIC } else { PE32_MAGIC };
    b.0[opt_start..opt_start + 2].copy_from_slice(&magic.to_le_bytes());
    let (count_off, dd_off) = if pe32_plus { (108, 112) } else { (92, 96) };
    put_u32(&mut b.0, opt_start + count_off, 16);
    put_u32(&mut b.0, opt_start + dd_off + 16, rsrc_rva);
    put_u32(&mut b.0, opt_start + dd_off + 20, len32(rsrc.len()));

    let raw_ptr = len32(b.0.len() + 40);
    let rsrc_len = len32(rsrc.len());
    b.raw(b".rsrc\0\0\0")
        .u32(rsrc_len)
        .u32(rsrc_rva)
        .u32(rsrc_len)
        .u32(raw_ptr)
        .raw(&[0u8; 16])
        .raw(rsrc);
    b.into_vec()
}

pub fn seeds() -> Vec<Seed> {
    let mono_rsrc = build_rsrc(&[(5, mono_dib())], &[(30, group(2, 2, 1, 5))]);
    let rgba_rsrc = build_rsrc(&[(1, rgba_dib())], &[(57, group(1, 1, 32, 1))]);
    let empty_rsrc = build_rsrc(&[], &[]);

    let mut cyclic_rsrc = Bytes::new();
    write_dir(&mut cyclic_rsrc, 1);
    cyclic_rsrc.u32(RT_GROUP_CURSOR).u32(DIR_FLAG);

    let mut bad_rva_pe = build_pe(false, RSRC_RVA, &empty_rsrc);
    put_u32(&mut bad_rva_pe, 0x40 + 24 + 96 + 16, 0x9000_0000);
    put_u32(&mut bad_rva_pe, 0x40 + 24 + 96 + 20, 64);

    vec![
        Seed::valid("pe32-mono", build_pe(false, RSRC_RVA, &mono_rsrc)),
        Seed::valid("pe32plus-rgba", build_pe(true, RSRC_RVA, &rgba_rsrc)),
        Seed::valid("no-cursors", build_pe(false, RSRC_RVA, &empty_rsrc)),
        Seed::invalid("cyclic-dir", build_pe(false, RSRC_RVA, &cyclic_rsrc.into_vec())),
        Seed::invalid("oob-rva", bad_rva_pe),
        Seed::invalid("truncated", b"MZ\x90\x00".to_vec()),
    ]
}
