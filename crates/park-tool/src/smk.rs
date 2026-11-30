//! `park-tool smk`: a Smacker video's frames as PNG files. Also accepts the BMP files that the
//! game names `.SMK` (`SIMPARK.SMK`), written as a single image.

use std::io;
use std::path::Path;

use anyhow::Context as _;
use park_formats::bmp::Bmp;
use park_smacker::Smacker;

use crate::encode;

/// Inclusive frame range to write; `None` ends are open.
#[derive(Debug, Clone, Copy)]
pub struct Range {
    pub first: Option<u32>,
    pub last: Option<u32>,
}

impl Range {
    fn contains(self, index: u32) -> bool {
        self.first.is_none_or(|f| index >= f) && self.last.is_none_or(|l| index <= l)
    }
}

pub fn run(out: &mut impl io::Write, input: &Path, dir: &Path, range: Range) -> anyhow::Result<()> {
    let bytes = std::fs::read(input).with_context(|| input.display().to_string())?;
    std::fs::create_dir_all(dir).with_context(|| dir.display().to_string())?;
    if bytes.starts_with(b"BM") {
        let bmp = Bmp::parse(&bytes)?;
        let path = dir.join("image.png");
        encode::write_png(&path, bmp.width, bmp.height, &bmp.to_rgba())?;
        writeln!(out, "BMP {} × {} -> {}", bmp.width, bmp.height, path.display())?;
        return Ok(());
    }

    let mut video = Smacker::new(bytes)?;
    let header = video.header().clone();
    writeln!(
        out,
        "{:?} {} × {}, {} frames at {:.2} fps, flags {:#x}{}",
        header.version,
        header.width,
        header.height,
        header.frame_count,
        header.fps(),
        header.flags,
        if header.audio.iter().any(Option::is_some) { ", has audio" } else { "" },
    )?;
    let (mut written, mut failed) = (0, 0);
    loop {
        let index = video.next_index();
        if range.last.is_some_and(|last| index > last) {
            break;
        }
        let frame = match video.next_frame() {
            Ok(Some(frame)) => frame,
            Ok(None) => break,
            Err(e) => {
                writeln!(out, "{e}")?;
                failed += 1;
                continue;
            }
        };
        if !range.contains(frame.index) {
            continue;
        }
        let rgba: Vec<u8> = frame
            .pixels
            .iter()
            .flat_map(|&i| {
                let [r, g, b] = frame.palette.get(usize::from(i)).copied().unwrap_or_default();
                [r, g, b, 255]
            })
            .collect();
        let path = dir.join(format!("frame_{:04}.png", frame.index));
        encode::write_png(&path, frame.width, frame.height, &rgba)?;
        written += 1;
    }
    writeln!(
        out,
        "{written} frames -> {}{}",
        dir.display(),
        if failed > 0 { format!(" ({failed} unreadable)") } else { String::new() }
    )?;
    Ok(())
}
