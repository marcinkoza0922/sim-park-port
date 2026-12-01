//! The presentation pipeline: an R8 index texture and an RGBA palette texture, combined in
//! the fragment shader into any render target.

use crate::framebuffer::{Framebuffer, Palette, Size};
use crate::scaling::Viewport;

const UNIFORM_SIZE: u64 = 48;

/// The index texture and the bind group that refers to it, recreated when the framebuffer
/// size changes.
#[derive(Debug)]
struct Source {
    size: Size,
    texture: wgpu::Texture,
    bind_group: wgpu::BindGroup,
}

#[derive(Debug)]
pub(crate) struct Renderer {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    uniforms: wgpu::Buffer,
    palette: wgpu::Texture,
    source: Option<Source>,
    border: wgpu::Color,
}

impl Renderer {
    /// A pipeline drawing into targets of `format`, which should be a non-sRGB format so that
    /// palette values reach the screen unchanged.
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("shader.wgsl"));
        let texture_entry = |binding, sample_type| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("present"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(UNIFORM_SIZE),
                    },
                    count: None,
                },
                texture_entry(1, wgpu::TextureSampleType::Uint),
                texture_entry(2, wgpu::TextureSampleType::Float { filterable: false }),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("present"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("present"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("present view"),
            size: UNIFORM_SIZE,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let palette =
            create_texture(device, "palette", Size::new(256, 1), wgpu::TextureFormat::Rgba8Unorm);
        Self { pipeline, layout, uniforms, palette, source: None, border: wgpu::Color::BLACK }
    }

    /// Uploads this frame's pixels, palette and placement. An empty framebuffer draws only
    /// the border.
    pub fn upload(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        fb: &Framebuffer,
        palette: &Palette,
        viewport: &Viewport,
        border: [u8; 3],
    ) {
        self.border = wgpu::Color {
            r: f64::from(border[0]) / 255.0,
            g: f64::from(border[1]) / 255.0,
            b: f64::from(border[2]) / 255.0,
            a: 1.0,
        };
        if fb.size().is_empty() {
            self.source = None;
            return;
        }
        if self.source.as_ref().is_none_or(|s| s.size != fb.size()) {
            self.source = Some(self.create_source(device, fb.size()));
        }
        if let Some(source) = &self.source {
            write_texture(queue, &source.texture, fb.size(), 1, fb.pixels());
        }
        write_texture(queue, &self.palette, Size::new(256, 1), 4, &palette.to_rgba());
        queue.write_buffer(&self.uniforms, 0, &uniform_bytes(viewport, border));
    }

    /// Records the render pass that fills `target` (of the format given to [`Renderer::new`]).
    pub fn draw(&self, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("present"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(self.border),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        if let Some(source) = &self.source {
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &source.bind_group, &[]);
            pass.draw(0..3, 0..1);
        }
    }

    fn create_source(&self, device: &wgpu::Device, size: Size) -> Source {
        let texture = create_texture(device, "indices", size, wgpu::TextureFormat::R8Uint);
        let view = |t: &wgpu::Texture| t.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("present"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: self.uniforms.as_entire_binding() },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view(&texture)),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&view(&self.palette)),
                },
            ],
        });
        Source { size, texture, bind_group }
    }
}

fn extent(size: Size) -> wgpu::Extent3d {
    wgpu::Extent3d { width: size.width, height: size.height, depth_or_array_layers: 1 }
}

fn create_texture(
    device: &wgpu::Device,
    label: &str,
    size: Size,
    format: wgpu::TextureFormat,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: extent(size),
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

fn write_texture(queue: &wgpu::Queue, texture: &wgpu::Texture, size: Size, bpp: u32, data: &[u8]) {
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        data,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(size.width * bpp),
            rows_per_image: Some(size.height),
        },
        extent(size),
    );
}

/// The shader's `View` uniform, little-endian as WGSL expects on every target we support.
fn uniform_bytes(v: &Viewport, border: [u8; 3]) -> [u8; 48] {
    let int = |n: u32| i32::try_from(n).unwrap_or(i32::MAX);
    let ints = [
        v.x,
        v.y,
        int(v.source.width),
        int(v.source.height),
        int(v.dest_size.width),
        int(v.dest_size.height),
        0,
        0,
    ];
    let floats = [border[0], border[1], border[2], 255].map(|c| f32::from(c) / 255.0);
    let mut out = [0; 48];
    let (words, _) = out.as_chunks_mut::<4>();
    for (w, i) in words.iter_mut().zip(ints) {
        *w = i.to_le_bytes();
    }
    for (w, f) in words.iter_mut().skip(8).zip(floats) {
        *w = f.to_le_bytes();
    }
    out
}
