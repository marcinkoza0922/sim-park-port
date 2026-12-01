//! Rendering without a window: the same GPU pipeline into an offscreen texture, read back
//! as RGBA and optionally written as PNG. Falls back to the CPU reference where no adapter
//! exists, so agents and tests can check output on any machine.

use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

use crate::Error;
use crate::convert;
use crate::framebuffer::{Framebuffer, Palette, Size, to_usize};
use crate::game::{Config, Context, Game};
use crate::gpu::{Gpu, Renderer};
use crate::scaling::Viewport;

/// Offscreen targets are plain RGBA8; no sRGB conversion, so values match the CPU reference.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// Which implementation renders a screenshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Backend {
    /// The GPU if an adapter exists, otherwise the CPU reference.
    #[default]
    Auto,
    Gpu,
    Cpu,
}

/// Which implementation actually rendered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rendered {
    /// On the GPU; the adapter's description.
    Gpu(String),
    Cpu,
}

#[derive(Debug)]
struct Target {
    size: Size,
    texture: wgpu::Texture,
    readback: wgpu::Buffer,
    padded_row: u32,
}

/// A GPU device and the presentation pipeline, drawing into offscreen images.
#[derive(Debug)]
pub struct Headless {
    gpu: Gpu,
    renderer: Renderer,
    target: Option<Target>,
}

impl Headless {
    /// Fails with [`Error::NoAdapter`] where there's no GPU (nor a software adapter).
    pub fn new() -> Result<Self, Error> {
        let gpu = Gpu::new(&Gpu::instance(None), None)?;
        let renderer = Renderer::new(&gpu.device, FORMAT);
        Ok(Self { gpu, renderer, target: None })
    }

    /// The adapter in use, e.g. "llvmpipe (Vulkan, Cpu)".
    pub fn adapter(&self) -> String {
        self.gpu.describe()
    }

    /// Renders `fb` with `palette` into a `viewport.target`-sized RGBA8 image.
    pub fn render(
        &mut self,
        fb: &Framebuffer,
        palette: &Palette,
        viewport: &Viewport,
        border: [u8; 3],
    ) -> Result<Vec<u8>, Error> {
        let max = self.gpu.max_texture_side();
        for size in [fb.size(), viewport.target] {
            if size.width > max || size.height > max || size.is_empty() {
                return Err(Error::TooLarge { size, max });
            }
        }
        let (device, queue) = (&self.gpu.device, &self.gpu.queue);
        if self.target.as_ref().is_none_or(|t| t.size != viewport.target) {
            self.target = Some(create_target(device, viewport.target));
        }
        let Some(target) = &self.target else { return Err(Error::Readback("no target".into())) };
        self.renderer.upload(device, queue, fb, palette, viewport, border);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let view = target.texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.renderer.draw(&mut encoder, &view);
        encoder.copy_texture_to_buffer(
            target.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &target.readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(target.padded_row),
                    rows_per_image: Some(target.size.height),
                },
            },
            wgpu::Extent3d {
                width: target.size.width,
                height: target.size.height,
                depth_or_array_layers: 1,
            },
        );
        queue.submit([encoder.finish()]);
        read_back(device, target)
    }
}

fn create_target(device: &wgpu::Device, size: Size) -> Target {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("headless target"),
        size: wgpu::Extent3d { width: size.width, height: size.height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let padded_row = (size.width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("headless readback"),
        size: u64::from(padded_row) * u64::from(size.height),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    Target { size, texture, readback, padded_row }
}

fn read_back(device: &wgpu::Device, target: &Target) -> Result<Vec<u8>, Error> {
    let (tx, rx) = mpsc::channel();
    target.readback.map_async(wgpu::MapMode::Read, .., move |result| {
        // The receiver only goes away if this function already returned with an error.
        tx.send(result).unwrap_or_default();
    });
    device.poll(wgpu::PollType::wait_indefinitely()).map_err(|e| Error::Readback(e.to_string()))?;
    rx.recv()
        .map_err(|e| Error::Readback(e.to_string()))?
        .map_err(|e| Error::Readback(e.to_string()))?;
    let row = to_usize(target.size.width) * 4;
    let mut out = Vec::with_capacity(row * to_usize(target.size.height));
    {
        let mapped =
            target.readback.get_mapped_range(..).map_err(|e| Error::Readback(e.to_string()))?;
        for padded in mapped.chunks(to_usize(target.padded_row)) {
            out.extend_from_slice(padded.get(..row).unwrap_or_default());
        }
    }
    target.readback.unmap();
    Ok(out)
}

/// Renders with the chosen backend. With [`Backend::Auto`], failing to set up a GPU device
/// (no adapter, or the device won't open) falls back to the CPU reference; errors while
/// rendering are returned.
pub fn render(
    fb: &Framebuffer,
    palette: &Palette,
    viewport: &Viewport,
    border: [u8; 3],
    backend: Backend,
) -> Result<(Vec<u8>, Rendered), Error> {
    let cpu = || (convert::render(fb, palette, viewport, border), Rendered::Cpu);
    match backend {
        Backend::Cpu => Ok(cpu()),
        Backend::Gpu | Backend::Auto => match Headless::new() {
            Ok(mut gpu) => {
                let rgba = gpu.render(fb, palette, viewport, border)?;
                Ok((rgba, Rendered::Gpu(gpu.adapter())))
            }
            Err(e @ (Error::NoAdapter(_) | Error::RequestDevice(_)))
                if backend == Backend::Auto =>
            {
                log::warn!("{e}; rendering on the CPU instead");
                Ok(cpu())
            }
            Err(e) => Err(e),
        },
    }
}

/// Writes row-major RGBA8 pixels as a PNG.
pub fn write_png(path: &Path, size: Size, rgba: &[u8]) -> Result<(), Error> {
    let io = |source| Error::Io { path: path.to_owned(), source };
    let file = File::create(path).map_err(io)?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), size.width, size.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(Error::Png)?;
    writer.write_image_data(rgba).map_err(Error::Png)?;
    writer.finish().map_err(Error::Png)
}

/// The size of a screenshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputSize {
    /// The framebuffer at this integer scale, no border.
    Scale(u32),
    /// A window of this size, scaled according to [`Config::scaling`] (or
    /// [`Context::set_scaling_mode`]), letterboxed.
    Window(Size),
}

/// What [`capture`] produces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Screenshot {
    pub path: PathBuf,
    pub size: OutputSize,
    pub backend: Backend,
}

/// Runs `game` headless: `ticks` updates, one draw, and the frame written to `shot.path`.
/// Returns which backend rendered and the image size.
pub fn capture<G: Game>(
    game: &mut G,
    config: &Config,
    ticks: u32,
    shot: &Screenshot,
) -> Result<(Rendered, Size), Error> {
    let mut ctx = Context::from_config(config);
    let window = match shot.size {
        OutputSize::Scale(s) => Size::new(
            config.framebuffer.width.saturating_mul(s.max(1)),
            config.framebuffer.height.saturating_mul(s.max(1)),
        ),
        OutputSize::Window(size) => size,
    };
    ctx.set_window_size(Some(window));
    let mut fb = Framebuffer::new(config.framebuffer);
    let mut palette = Palette::default();
    for _ in 0..ticks {
        game.update(&mut ctx);
    }
    game.draw(&mut fb, &mut palette);
    let viewport = match shot.size {
        OutputSize::Scale(s) => {
            let s = s.max(1);
            let image = Size::new(fb.width().saturating_mul(s), fb.height().saturating_mul(s));
            Viewport::with_scale(fb.size(), image, s)
        }
        OutputSize::Window(size) => Viewport::fit_with(fb.size(), size, ctx.scaling_mode()),
    };
    let (rgba, rendered) = render(&fb, &palette, &viewport, config.border, shot.backend)?;
    write_png(&shot.path, viewport.target, &rgba)?;
    Ok((rendered, viewport.target))
}
