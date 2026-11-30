//! The window's wgpu surface: format choice, configuration and frame acquisition.

use std::sync::Arc;

use winit::window::Window;

use crate::Error;
use crate::framebuffer::Size;
use crate::gpu::Gpu;

/// Result of asking for the next frame.
pub(super) enum Acquired {
    Frame(wgpu::SurfaceTexture),
    /// Nothing to draw into this time (minimised, occluded, timed out); try next frame.
    Skip,
    /// The surface must be recreated from the window.
    Lost,
}

#[derive(Debug)]
pub(super) struct WindowSurface {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    /// The format rendered into: the surface format without sRGB encoding, so palette values
    /// reach the screen unchanged.
    view_format: wgpu::TextureFormat,
    configured: bool,
    /// The last frame was suboptimal: reconfigure before the next one.
    stale: bool,
}

impl WindowSurface {
    /// Wraps a surface already created for `window` and configures it for `gpu`.
    pub fn new(
        surface: wgpu::Surface<'static>,
        window: &Arc<Window>,
        gpu: &Gpu,
        vsync: bool,
    ) -> Result<Self, Error> {
        let caps = surface.get_capabilities(&gpu.adapter);
        let (format, view_format) =
            choose_format(&caps.formats).ok_or(Error::SurfaceUnsupported)?;
        let size = window.inner_size();
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width,
            height: size.height,
            present_mode: if vsync {
                wgpu::PresentMode::AutoVsync
            } else {
                wgpu::PresentMode::AutoNoVsync
            },
            desired_maximum_frame_latency: 2,
            color_space: wgpu::SurfaceColorSpace::Auto,
            alpha_mode: caps.alpha_modes.first().copied().unwrap_or(wgpu::CompositeAlphaMode::Auto),
            view_formats: if view_format == format { Vec::new() } else { vec![view_format] },
        };
        let mut this = Self { surface, config, view_format, configured: false, stale: false };
        this.configure(gpu);
        Ok(this)
    }

    pub fn view_format(&self) -> wgpu::TextureFormat {
        self.view_format
    }

    /// Current size in physical pixels (may be zero while minimised).
    pub fn size(&self) -> Size {
        Size::new(self.config.width, self.config.height)
    }

    pub fn resize(&mut self, gpu: &Gpu, size: Size) {
        let max = gpu.max_texture_side();
        self.config.width = size.width.min(max);
        self.config.height = size.height.min(max);
        self.configure(gpu);
    }

    fn configure(&mut self, gpu: &Gpu) {
        // A zero-sized surface can't be configured; wait for the next resize.
        self.configured = !self.size().is_empty();
        if self.configured {
            self.surface.configure(&gpu.device, &self.config);
        }
    }

    pub fn acquire(&mut self, gpu: &Gpu) -> Acquired {
        if self.stale {
            self.stale = false;
            self.configure(gpu);
        }
        if !self.configured {
            return Acquired::Skip;
        }
        match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame) => Acquired::Frame(frame),
            wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                // Draw this one, then reconfigure for the next.
                self.stale = true;
                Acquired::Frame(frame)
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                Acquired::Skip
            }
            wgpu::CurrentSurfaceTexture::Outdated => {
                self.configure(gpu);
                Acquired::Skip
            }
            wgpu::CurrentSurfaceTexture::Lost => Acquired::Lost,
            wgpu::CurrentSurfaceTexture::Validation => {
                log::error!("surface validation error while acquiring a frame");
                Acquired::Skip
            }
        }
    }
}

/// Prefers a plain 8-bit non-sRGB format; otherwise takes the first format and renders
/// through a non-sRGB view of it. Returns (surface format, view format).
fn choose_format(
    formats: &[wgpu::TextureFormat],
) -> Option<(wgpu::TextureFormat, wgpu::TextureFormat)> {
    use wgpu::TextureFormat::{Bgra8Unorm, Rgba8Unorm};
    formats
        .iter()
        .find(|f| matches!(f, Bgra8Unorm | Rgba8Unorm))
        .map(|&f| (f, f))
        .or_else(|| formats.first().map(|&f| (f, f.remove_srgb_suffix())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use wgpu::TextureFormat as F;

    #[test]
    fn prefers_plain_8_bit_formats() {
        assert_eq!(
            choose_format(&[F::Bgra8UnormSrgb, F::Bgra8Unorm]),
            Some((F::Bgra8Unorm, F::Bgra8Unorm))
        );
        assert_eq!(choose_format(&[F::Rgba8UnormSrgb]), Some((F::Rgba8UnormSrgb, F::Rgba8Unorm)));
        assert_eq!(choose_format(&[]), None);
    }
}
