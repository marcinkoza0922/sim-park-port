# Provenance

`park-smacker` is a Rust port of FFmpeg's Smacker code. It is licensed under the
**GNU Lesser General Public License, version 2.1 or later** (see `LICENSE`, copied from
FFmpeg's `COPYING.LGPLv2.1`), like the code it derives from. The rest of the SimPark port is
GPL-3.0-or-later, which can incorporate LGPL-2.1-or-later code.

## Source

- **FFmpeg 8.1.3**, release tarball `https://ffmpeg.org/releases/ffmpeg-8.1.3.tar.xz`
  (SHA-256 `7138d28c96d9d3e3af4ee3d8cad72741f8ffb40da90c1112235dea3ecd3178a3`), the version
  of the local `ffmpeg` used as the test oracle.
- Original authors: Copyright (c) 2006 Konstantin Shishkov, and the FFmpeg developers.
  FFmpeg's own code cites the format description at
  <https://wiki.multimedia.cx/index.php?title=Smacker>.

## What was ported, and where it lives

| FFmpeg file | Functions | Rust module |
|---|---|---|
| `libavformat/smacker.c` | `smacker_read_header` | `src/header.rs` |
| `libavformat/smacker.c` | `smacker_read_packet` (palette chunks, audio chunk skipping, video packet framing), `smk_pal` | `src/palette.rs`, `src/lib.rs` (`Smacker::demux`) |
| `libavcodec/smacker.c` | `smacker_decode_tree`, `smacker_decode_bigtree`, `smacker_decode_header_tree`, `decode_header_trees`, `last_reset`, `smk_get_code` | `src/trees.rs` |
| `libavcodec/smacker.c` | `decode_frame`, `block_runs` | `src/video.rs` |
| `libavcodec/get_bits.h` | little-endian bit reading (`get_bits1`, `get_bits`, `get_bits_left`) | `src/bits.rs` |

## Changes from FFmpeg

- Structure: one decoder object instead of a demuxer and codec joined by packets; the palette
  goes straight from the demuxer state to the caller instead of through a packet header.
- Huffman decoding of the 8-bit trees walks the tree instead of building FFmpeg's VLC lookup
  tables (`ff_vlc_init_from_lengths`); the codes are identical, since FFmpeg assigns them in
  tree order. These trees are used only while reading the file header.
- Memory safety: every buffer access is bounds-checked; reads past the end of the input return
  zeros, matching FFmpeg's zeroed input padding.
- Limits added for hostile input: pictures over 2^24 pixels are rejected, and the frame table
  and trees must fit in the file before anything is allocated.
- Timing: a frame-rate field of 0 is read as 10 fps (the format description's rule); FFmpeg
  leaves it undefined.
- Not ported: Smacker audio decoding (`smka_decode_frame`), Bink audio, seeking by index.
  Audio chunks are handed to the caller undecoded.
- A frame whose data runs past the end of the file ends the stream (FFmpeg keeps returning
  errors until the frame count is exhausted).
