//! GPU context setup and backend selection.

/// Errors from GPU setup and readback.
#[derive(Debug, thiserror::Error)]
pub enum GpuError {
    /// No adapter satisfies the request (no GPU and no software fallback installed).
    #[error("no compatible GPU adapter: {0}")]
    NoAdapter(String),
    /// The adapter refused to create a device.
    #[error("cannot create GPU device: {0}")]
    Device(String),
    /// Reading the rendered image back failed.
    #[error("GPU readback failed: {0}")]
    Readback(String),
}

/// Texture format of the composite buffer.
pub const COMPOSITE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// Texture format of a composite mixed in linear light: 8 bits are too few for dark light, and
/// added layers go past white until the post pass.
pub const LIGHT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// Whether `device` can draw, blend and filter [`LIGHT_FORMAT`].
#[must_use]
pub fn light_supported(device: &wgpu::Device) -> bool {
    let can = LIGHT_FORMAT.guaranteed_format_features(device.features());
    can.allowed_usages
        .contains(wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING)
        && can.flags.contains(
            wgpu::TextureFormatFeatureFlags::BLENDABLE
                | wgpu::TextureFormatFeatureFlags::FILTERABLE,
        )
}

/// Instance, adapter, device and queue.
pub struct GpuContext {
    /// wgpu instance; the app uses it to create window surfaces.
    pub instance: wgpu::Instance,
    /// Chosen adapter.
    pub adapter: wgpu::Adapter,
    /// Logical device.
    pub device: wgpu::Device,
    /// Command queue.
    pub queue: wgpu::Queue,
}

/// The backends lumap lets wgpu choose from: `WGPU_BACKEND` when set, otherwise DirectX 12
/// alone on Windows and wgpu's primary backends elsewhere.
///
/// wgpu lists Vulkan before DirectX 12 on Windows, and some Intel Vulkan drivers crash the
/// process (an access violation, no message) when the device is created, which took the
/// 0.3.0 installer down on first launch. DirectX 12 is present on every Windows 10 and 11
/// and renders the same pixels (the golden tests prove it), so it is the one to trust.
#[must_use]
pub fn preferred_backends() -> wgpu::Backends {
    preferred_backends_for(std::env::var("WGPU_BACKEND").ok().as_deref(), cfg!(windows))
}

/// [`preferred_backends`] with its inputs passed in.
#[must_use]
pub fn preferred_backends_for(env: Option<&str>, windows: bool) -> wgpu::Backends {
    if let Some(names) = env.filter(|s| !s.trim().is_empty()) {
        let backends = wgpu::Backends::from_comma_list(names);
        if !backends.is_empty() {
            return backends;
        }
    }
    if windows {
        wgpu::Backends::DX12
    } else {
        wgpu::Backends::PRIMARY
    }
}

/// The instance descriptor every lumap instance is created from: [`preferred_backends`] and
/// wgpu's other environment overrides.
#[must_use]
pub fn instance_descriptor() -> wgpu::InstanceDescriptor {
    wgpu::InstanceDescriptor {
        backends: preferred_backends(),
        ..wgpu::InstanceDescriptor::new_without_display_handle_from_env()
    }
}

impl GpuContext {
    /// Creates a context with no surface, suitable for headless rendering. Honours the
    /// `WGPU_BACKEND` and `WGPU_ADAPTER_NAME` environment variables like wgpu's own examples,
    /// and prefers DirectX 12 on Windows (see [`preferred_backends`]).
    pub fn headless() -> Result<Self, GpuError> {
        let instance = wgpu::Instance::new(instance_descriptor());
        Self::with_instance(instance, None)
    }

    /// Creates a headless context for tests, panicking when `LUMAP_REQUIRE_GPU` is set and no
    /// adapter is available, and printing a skip notice otherwise.
    #[must_use]
    pub fn headless_for_test(label: &str) -> Option<Self> {
        match Self::headless() {
            Ok(ctx) => Some(ctx),
            Err(e) => {
                let require =
                    std::env::var("LUMAP_REQUIRE_GPU").is_ok_and(|v| !v.trim().is_empty());
                assert!(!require, "LUMAP_REQUIRE_GPU is set ({label}) but: {e}");
                log::warn!("skipping GPU test ({label}): no adapter ({e})");
                None
            }
        }
    }

    /// Creates a context on an existing instance, optionally compatible with a surface.
    pub fn with_instance(
        instance: wgpu::Instance,
        surface: Option<&wgpu::Surface<'_>>,
    ) -> Result<Self, GpuError> {
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface: surface,
            ..Default::default()
        }))
        .map_err(|e| GpuError::NoAdapter(e.to_string()))?;
        log::info!("GPU adapter: {:?}", adapter.get_info());
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("lumap"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
            ..Default::default()
        }))
        .map_err(|e| GpuError::Device(e.to_string()))?;
        Ok(Self {
            instance,
            adapter,
            device,
            queue,
        })
    }
}
