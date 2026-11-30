//! Compares a park-game frame with a `ref-driver` screenshot of the same screen: prints how
//! many pixels differ (overall and inside an optional rectangle) and writes a side-by-side
//! image (ours | reference | differences in red over the dimmed reference).
//!
//! ```sh
//! cargo run -p park-game --example shot_diff -- ours.png ref.png out.png [x y w h]
//! ```

#![expect(clippy::indexing_slicing, reason = "a dev tool; image sizes are checked up front")]

use std::fs::File;
use std::io::{BufWriter, Write as _};

use anyhow::{Context as _, bail};

struct Image {
    width: usize,
    height: usize,
    rgb: Vec<[u8; 3]>,
}

fn load(path: &str) -> anyhow::Result<Image> {
    let decoder =
        png::Decoder::new(std::io::BufReader::new(File::open(path).context(path.to_owned())?));
    let mut reader = decoder.read_info()?;
    let mut buf = vec![0; reader.output_buffer_size().context("size")?];
    let info = reader.next_frame(&mut buf)?;
    let channels = match info.color_type {
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        other => bail!("{path}: unsupported colour type {other:?}"),
    };
    let rgb = buf
        .chunks_exact(channels)
        .take(info.width as usize * info.height as usize)
        .map(|p| [p[0], p[1], p[2]])
        .collect();
    Ok(Image { width: info.width as usize, height: info.height as usize, rgb })
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [ours, theirs, out, rest @ ..] = args.as_slice() else {
        bail!("usage: shot_diff OURS.png REF.png OUT.png [x y w h]");
    };
    let rect: Vec<usize> = rest.iter().map(|s| s.parse()).collect::<Result<_, _>>()?;
    let (mine, refs) = (load(ours)?, load(theirs)?);
    if (mine.width, mine.height) != (refs.width, refs.height) {
        bail!("sizes differ: {}x{} vs {}x{}", mine.width, mine.height, refs.width, refs.height);
    }
    let (w, h) = (mine.width, mine.height);
    let region = match rect.as_slice() {
        [x, y, rw, rh] => (*x, *y, x + rw, y + rh),
        _ => (0, 0, w, h),
    };
    let mut differ = 0usize;
    let mut bbox = (usize::MAX, usize::MAX, 0, 0);
    let mut side = vec![[0u8; 3]; w * 3 * h];
    for y in 0..h {
        for x in 0..w {
            let (pa, pb) = (mine.rgb[y * w + x], refs.rgb[y * w + x]);
            let inside = x >= region.0 && x < region.2 && y >= region.1 && y < region.3;
            let same = pa == pb;
            if !same && inside {
                differ += 1;
                bbox = (bbox.0.min(x), bbox.1.min(y), bbox.2.max(x), bbox.3.max(y));
            }
            side[y * w * 3 + x] = pa;
            side[y * w * 3 + w + x] = pb;
            side[y * w * 3 + 2 * w + x] =
                if same || !inside { pb.map(|v| v / 3) } else { [255, 0, 0] };
        }
    }
    let area = (region.2 - region.0) * (region.3 - region.1);
    let mut stdout = std::io::stdout().lock();
    writeln!(
        stdout,
        "{differ} of {area} pixels differ ({:.2}%), bounding box {:?}",
        100.0 * differ as f64 / area.max(1) as f64,
        (differ > 0).then_some(bbox)
    )?;
    let file = BufWriter::new(File::create(out)?);
    let mut enc = png::Encoder::new(file, u32::try_from(w * 3)?, u32::try_from(h)?);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header()?;
    writer.write_image_data(&side.concat())?;
    Ok(())
}
