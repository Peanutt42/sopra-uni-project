use crate::{
	GpuContext, InstanceBufferHandle,
	depth_texture::DepthTexture,
	draw_command::{DrawCommand, DrawQueue},
	instance_data::Model_InstanceData,
};
use sphynx_egui::EguiRenderer;
#[cfg(target_arch = "wasm32")]
use sphynx_logging::warning;
use sphynx_logging::{error, info};
use std::sync::Arc;
use thiserror::Error;
use wgpu::{
	Backends, Color, CommandEncoderDescriptor, CurrentSurfaceTexture, DeviceDescriptor,
	ExperimentalFeatures, Features, Instance, InstanceDescriptor, Limits, LoadOp, MemoryHints,
	Operations, PowerPreference, PresentMode, RenderPassColorAttachment, RenderPassDescriptor,
	RequestAdapterOptions, StoreOp, Surface, SurfaceConfiguration, TextureViewDescriptor, Trace,
};
use winit::dpi::PhysicalSize;
use winit::window::Window;

/// all possible errors when creating the wgpu renderer
#[derive(Debug, Error)]
pub enum CreateRendererError {
	#[error(transparent)]
	CreateSurfaceError(#[from] wgpu::CreateSurfaceError),
	#[error("failed to find an appropriate adapter: {0}")]
	FailedToFindAdapter(#[from] wgpu::RequestAdapterError),
	#[error(transparent)]
	RequestDeviceError(#[from] wgpu::RequestDeviceError),
	#[error("failed to get surface config")]
	FailedToGetSurfaceConfig,
	#[cfg(target_arch = "wasm32")]
	#[error("failed to initialize WebGPU or the WebGL2 fallback: {0}")]
	FailedToInitializeWGPUOrWebGL2(Box<CreateRendererError>),
}

pub type CreateRendererResult = Result<Renderer, CreateRendererError>;

/// stores all wgpu handles for rendering to the game window
pub struct Renderer {
	surface: Surface<'static>,
	window: Arc<Window>,
	gpu_context: GpuContext,
	pub swapchain_config: SurfaceConfiguration,
	depth_texture: DepthTexture,
	draw_queue: DrawQueue,
	pub egui_renderer: EguiRenderer,
}

impl Renderer {
	pub async fn new(window: Arc<Window>, vsync: bool) -> CreateRendererResult {
		#[cfg(target_arch = "wasm32")]
		{
			if wgpu::util::is_browser_webgpu_supported().await {
				match Self::new_with_backend(window.clone(), vsync, Some(Backends::BROWSER_WEBGPU))
					.await
				{
					Ok(renderer) => return Ok(renderer),
					Err(webgpu_error) => {
						warning!(
							Rendering,
							"WebGPU is available but initialization failed ({webgpu_error:#}), \
							 falling back to WebGL2"
						);
					}
				}
			} else {
				info!(Rendering, "WebGPU is not available, using WebGL2");
			}

			Self::new_with_backend(window, vsync, Some(Backends::GL))
				.await
				.map_err(|create_error| {
					CreateRendererError::FailedToInitializeWGPUOrWebGL2(Box::new(create_error))
				})
		}

		#[cfg(not(target_arch = "wasm32"))]
		{
			Self::new_with_backend(window, vsync, None).await
		}
	}

	async fn new_with_backend(
		window: Arc<Window>,
		vsync: bool,
		backends: Option<Backends>,
	) -> CreateRendererResult {
		let mut size = window.inner_size();
		size.width = size.width.max(1);
		size.height = size.height.max(1);

		let instance = match backends {
			Some(backends) => {
				let mut descriptor = InstanceDescriptor::new_without_display_handle();
				descriptor.backends = backends;
				Instance::new(descriptor)
			}
			None => Instance::default(),
		};

		// On the WebGPU backend the surface is not needed to request an adapter.
		// Delaying its creation avoids creating a WebGPU canvas context until the
		// device has been acquired, which keeps the WebGL fallback possible if the
		// adapter/device request fails.
		let pending_surface = match backends {
			#[cfg(target_arch = "wasm32")]
			Some(Backends::BROWSER_WEBGPU) => None,
			_ => Some(instance.create_surface(window.clone())?),
		};

		let adapter = instance
			.request_adapter(&RequestAdapterOptions {
				power_preference: PowerPreference::default(),
				force_fallback_adapter: false,
				compatible_surface: pending_surface.as_ref(),
				apply_limit_buckets: false,
			})
			.await?;

		let adapter_info = adapter.get_info();
		info!(
			Rendering,
			"{:?}: {}", adapter_info.backend, adapter_info.name
		);

		let (device, queue) = adapter
			.request_device(&DeviceDescriptor {
				label: None,
				required_features: Features::empty(),
				required_limits: Limits::downlevel_webgl2_defaults()
					.using_resolution(adapter.limits()),
				experimental_features: ExperimentalFeatures::default(),
				memory_hints: MemoryHints::default(),
				trace: Trace::default(),
			})
			.await?;

		let surface = match pending_surface {
			Some(surface) => surface,
			None => instance.create_surface(window.clone())?,
		};

		let mut swapchain_config = surface
			.get_default_config(&adapter, size.width, size.height)
			.ok_or(CreateRendererError::FailedToGetSurfaceConfig)?;
		let swapchain_capabilities = surface.get_capabilities(&adapter);
		swapchain_config.format = swapchain_capabilities.formats[0];
		let swapchain_texture_view_format = swapchain_config.format.add_srgb_suffix();
		swapchain_config.view_formats = vec![swapchain_texture_view_format];
		// WebGL2 only supports vsync-controlled presentation.
		#[cfg(target_arch = "wasm32")]
		{
			let _ = vsync;
			swapchain_config.present_mode = PresentMode::Fifo;
		}
		#[cfg(not(target_arch = "wasm32"))]
		{
			swapchain_config.present_mode = if vsync {
				PresentMode::AutoVsync
			} else {
				PresentMode::AutoNoVsync
			};
		}
		surface.configure(&device, &swapchain_config);

		let gpu = GpuContext::new(
			device,
			queue,
			swapchain_texture_view_format,
			DepthTexture::FORMAT,
		);
		let depth_texture = DepthTexture::new(gpu.device(), &swapchain_config);

		let egui_renderer = EguiRenderer::new(
			gpu.device(),
			gpu.target_format(),
			None,
			1,
			window.clone(),
			1.0,
		);

		Ok(Self {
			surface,
			window,
			gpu_context: gpu,
			swapchain_config,
			depth_texture,
			draw_queue: Vec::new(),
			egui_renderer,
		})
	}

	pub fn gpu_context(&self) -> &GpuContext {
		&self.gpu_context
	}

	pub fn gpu_context_mut(&mut self) -> &mut GpuContext {
		&mut self.gpu_context
	}

	pub fn target_format(&self) -> wgpu::TextureFormat {
		self.gpu_context.target_format()
	}

	pub fn clear_draws(&mut self) {
		self.draw_queue.clear();
	}

	pub fn submit_draw(&mut self, command: DrawCommand) {
		self.draw_queue.push(command);
	}

	pub fn draw_queue(&self) -> &[DrawCommand] {
		&self.draw_queue
	}

	pub fn set_instances(
		&mut self,
		handle: InstanceBufferHandle,
		instances: Vec<Model_InstanceData>,
	) {
		self.gpu_context.set_instance_data(handle, instances);
	}

	/// must be called when window is resized
	pub fn resize(&mut self, new_size: PhysicalSize<u32>) {
		self.reconfigure(new_size);
	}

	/// (Re)configures the swapchain and recreates the size-dependent
	/// attachments for `new_size`. Safe to call whenever the surface may have
	/// been invalidated (resizes, tiling window managers, fullscreening, ...).
	fn reconfigure(&mut self, new_size: PhysicalSize<u32>) {
		self.swapchain_config.width = new_size.width.max(1);
		self.swapchain_config.height = new_size.height.max(1);
		self.surface
			.configure(self.gpu_context.device(), &self.swapchain_config);

		self.depth_texture = DepthTexture::new(self.gpu_context.device(), &self.swapchain_config);
	}

	/// renders a new frame
	pub fn update(
		&mut self,
		_delta_time: f32,
		egui_callback: impl FnOnce(&sphynx_egui::egui::Context),
	) {
		let surface_texture = match self.surface.get_current_texture() {
			CurrentSurfaceTexture::Success(surface_texture) => surface_texture,
			CurrentSurfaceTexture::Lost | CurrentSurfaceTexture::Outdated => {
				self.reconfigure(self.window.inner_size());
				return;
			}
			CurrentSurfaceTexture::Suboptimal(surface_texture) => {
				drop(surface_texture); // important! must be dropped before reconfiguring!
				self.reconfigure(self.window.inner_size());
				return;
			}
			CurrentSurfaceTexture::Timeout | CurrentSurfaceTexture::Occluded => return,
			CurrentSurfaceTexture::Validation => {
				error!(
					Rendering,
					"Validation error on surface.get_current_texture(), reconfiguring surface"
				);
				self.reconfigure(self.window.inner_size());
				return;
			}
		};

		let surface_texture_view = surface_texture.texture.create_view(&TextureViewDescriptor {
			// use a srgb view on the swapchain texture to ensure we render sRGB even if the
			// swapchain texture is not sRGB itself
			format: Some(self.gpu_context.target_format()),
			..Default::default()
		});

		let mut encoder = self
			.gpu_context
			.device()
			.create_command_encoder(&CommandEncoderDescriptor { label: None });

		encoder.push_debug_group("3d scene renderer");
		{
			let mut rpass = encoder.begin_render_pass(&RenderPassDescriptor {
				label: Some("Main Renderpass"),
				color_attachments: &[Some(RenderPassColorAttachment {
					view: &surface_texture_view,
					resolve_target: None,
					ops: Operations {
						load: LoadOp::Clear(Color::BLACK),
						store: StoreOp::Store,
					},
					depth_slice: None,
				})],
				depth_stencil_attachment: Some(self.depth_texture.get_attachment()),
				timestamp_writes: None,
				occlusion_query_set: None,
				multiview_mask: None,
			});

			for command in &self.draw_queue {
				for (group, bind_group) in command.bind_groups.iter().enumerate() {
					if let Some(handle) = bind_group {
						rpass.set_bind_group(
							group as u32,
							&self.gpu_context.bind_group(*handle).bind_group,
							&[],
						);
					}
				}

				self.gpu_context.shader(command.shader).bind(&mut rpass);
				let mesh = self.gpu_context.mesh(command.mesh);
				match command.instances {
					Some(handle) => {
						mesh.draw_instanced(self.gpu_context.instance_buffer(handle), &mut rpass)
					}
					None => mesh.draw(&mut rpass),
				}
			}
		}
		encoder.pop_debug_group();

		encoder.push_debug_group("egui renderer");
		{
			self.egui_renderer.begin_frame();

			egui_callback(self.egui_renderer.context());

			self.egui_renderer.end_frame_and_draw(
				self.gpu_context.device(),
				self.gpu_context.queue(),
				&mut encoder,
				&surface_texture_view,
				&self.swapchain_config,
			);
		}
		encoder.pop_debug_group();

		self.gpu_context.queue().submit(Some(encoder.finish()));
		self.gpu_context.queue().present(surface_texture);
	}
}
