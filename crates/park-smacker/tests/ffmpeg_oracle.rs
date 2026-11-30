//! Decodes every Smacker file of the player's copy and compares each frame (indices and
//! palette) with the local `ffmpeg`. Skipped without game files (`$SIMPARK_DIR`, or `SIMPARK/`
//! at the workspace root) or without `ffmpeg` on `PATH`.

#![expect(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "test code: failing loudly is the point"
)]

use std::path::{Path, PathBuf};
use std::process::Command;

use park_smacker::Smacker;

fn data_dir() -> Option<PathBuf> {
    let workspace_copy = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../SIMPARK");
    let root = std::env::var_os("SIMPARK_DIR").map_or(workspace_copy, PathBuf::from);
    std::fs::read_dir(&root)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .find(|p| p.is_dir() && p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("DATA")))
}

fn smk_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("smk")))
        .collect();
    files.sort();
    files
}

fn have_ffmpeg() -> bool {
    Command::new("ffmpeg").arg("-version").output().is_ok_and(|o| o.status.success())
}

/// `FFmpeg`'s raw `pal8` output: per frame, the indices then 256 native-endian `0xAARRGGBB` words.
fn ffmpeg_frames(path: &Path) -> Vec<u8> {
    let output = Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(path)
        .args(["-map", "0:v", "-fps_mode", "passthrough", "-f", "rawvideo", "-pix_fmt", "pal8"])
        .arg("-")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}: {}",
        path.display(),
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

/// Returns the number of frames compared.
fn compare(path: &Path) -> usize {
    let name = path.file_name().unwrap().to_string_lossy();
    let bytes = std::fs::read(path).unwrap();
    let mut video = Smacker::new(bytes.as_slice()).unwrap();
    let header = video.header().clone();
    let pixels = usize::try_from(header.width * header.height).unwrap();
    let expected = ffmpeg_frames(path);
    let frame_len = pixels + 1024;
    assert_eq!(expected.len() % frame_len, 0, "{name}: odd ffmpeg output size");
    let mut reference = expected.chunks_exact(frame_len);
    let mut count = 0;
    while let Some(frame) = video.next_frame().unwrap() {
        let reference =
            reference.next().unwrap_or_else(|| panic!("{name}: ffmpeg has fewer frames"));
        let (indices, palette) = reference.split_at(pixels);
        if let Some(at) = frame.pixels.iter().zip(indices).position(|(a, b)| a != b) {
            let width = usize::try_from(header.width).unwrap();
            panic!(
                "{name} frame {}: pixel ({}, {}) is {}, ffmpeg has {}",
                frame.index,
                at % width,
                at / width,
                frame.pixels[at],
                indices[at]
            );
        }
        for (i, (ours, theirs)) in frame.palette.iter().zip(palette.as_chunks::<4>().0).enumerate()
        {
            let [b, g, r, _] = *theirs;
            assert_eq!(*ours, [r, g, b], "{name} frame {}: palette entry {i}", frame.index);
        }
        count += 1;
    }
    assert!(reference.next().is_none(), "{name}: ffmpeg has more frames than our {count}");
    assert_eq!(count, usize::try_from(header.frame_count).unwrap(), "{name}");
    count
}

#[test]
fn every_frame_matches_ffmpeg() {
    let Some(dir) = data_dir() else {
        eprintln!("skipped: no SimPark files found");
        return;
    };
    if !have_ffmpeg() {
        eprintln!("skipped: no ffmpeg on PATH");
        return;
    }
    let mut videos = smk_files(&dir);
    videos.retain(|p| std::fs::read(p).unwrap().starts_with(b"SMK"));
    assert!(!videos.is_empty(), "no Smacker files in {}", dir.display());
    let frames: usize = std::thread::scope(|s| {
        #[expect(clippy::needless_collect, reason = "spawn every thread before joining any")]
        let handles: Vec<_> = videos.iter().map(|p| s.spawn(|| compare(p))).collect();
        handles.into_iter().map(|h| h.join().unwrap()).sum()
    });
    eprintln!("{} files, {frames} frames identical to ffmpeg", videos.len());
    assert!(frames > 0);
}
