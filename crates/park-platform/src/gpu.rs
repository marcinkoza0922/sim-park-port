//! wgpu device setup shared by the window and headless paths.

mod renderer;

pub(crate) use renderer::Renderer;

use crate::Error;

/// An adapter with its device and queue.
#[derive(Debug)]
pub(crate) struct Gpu {
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

impl Gpu {
    /// Picks an adapter able to present to `surface` if one is given, and opens a device
    /// with downlevel (WebGL 2 class) limits raised to the adapter's texture size, so large
    /// windows work everywhere. See [`pick_adapter`] for the environment overrides.
    pub fn new(
        instance: &wgpu::Instance,
        surface: Option<&wgpu::Surface<'_>>,
    ) -> Result<Self, Error> {
        let adapter = pollster::block_on(pick_adapter(instance, surface))?;
        let required_limits =
            wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits());
        let descriptor = wgpu::DeviceDescriptor {
            label: Some("park-platform"),
            required_limits,
            ..Default::default()
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&descriptor))
            .map_err(Error::RequestDevice)?;
        Ok(Self { adapter, device, queue })
    }

    /// An instance using the backends named in `WGPU_BACKEND`, or all of them.
    pub fn instance(display: Option<Box<dyn wgpu::wgt::WgpuHasDisplayHandle>>) -> wgpu::Instance {
        let descriptor = match display {
            Some(display) => wgpu::InstanceDescriptor::new_with_display_handle_from_env(display),
            None => wgpu::InstanceDescriptor::new_without_display_handle_from_env(),
        };
        wgpu::Instance::new(descriptor)
    }

    /// "name (backend, device type)", for logs and test output.
    pub fn describe(&self) -> String {
        let info = self.adapter.get_info();
        format!("{} ({:?}, {:?})", info.name, info.backend, info.device_type)
    }

    pub fn max_texture_side(&self) -> u32 {
        self.device.limits().max_texture_dimension_2d
    }
}

/// The first adapter whose name contains `$WGPU_ADAPTER_NAME` (case-insensitive) if that is
/// set and matches, otherwise wgpu's choice for `$WGPU_POWER_PREF` (default: no preference).
/// Unlike `wgpu::util::initialize_adapter_from_env`, a name that matches nothing falls back
/// instead of panicking.
async fn pick_adapter(
    instance: &wgpu::Instance,
    surface: Option<&wgpu::Surface<'_>>,
) -> Result<wgpu::Adapter, Error> {
    if let Some(wanted) = std::env::var("WGPU_ADAPTER_NAME").ok().map(|n| n.to_lowercase()) {
        let adapters = instance.enumerate_adapters(wgpu::Backends::all()).await;
        let found = adapters.into_iter().find(|a| {
            a.get_info().name.to_lowercase().contains(&wanted)
                && surface.is_none_or(|s| a.is_surface_supported(s))
        });
        if let Some(adapter) = found {
            return Ok(adapter);
        }
        log::warn!("no adapter matches WGPU_ADAPTER_NAME={wanted:?}; using the default");
    }
    let options = wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::from_env().unwrap_or_default(),
        compatible_surface: surface,
        ..Default::default()
    };
    instance.request_adapter(&options).await.map_err(Error::NoAdapter)
}
