use std::io;
use std::path::PathBuf;

use crate::framebuffer::Size;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("no suitable GPU adapter")]
    NoAdapter(#[source] wgpu::RequestAdapterError),
    #[error("could not open the GPU device")]
    RequestDevice(#[source] wgpu::RequestDeviceError),
    #[error("could not create the window surface")]
    CreateSurface(#[source] wgpu::CreateSurfaceError),
    #[error("the window surface supports no usable format on this adapter")]
    SurfaceUnsupported,
    #[error("window system error")]
    EventLoop(#[source] winit::error::EventLoopError),
    #[error("could not create the window")]
    Window(#[source] winit::error::OsError),
    #[error("{}×{} exceeds the GPU's texture size limit of {max}", .size.width, .size.height)]
    TooLarge { size: Size, max: u32 },
    #[error("reading the image back from the GPU failed: {0}")]
    Readback(String),
    #[error("{}", .path.display())]
    Io { path: PathBuf, source: io::Error },
    #[error("PNG encoding failed")]
    Png(#[source] png::EncodingError),
}
