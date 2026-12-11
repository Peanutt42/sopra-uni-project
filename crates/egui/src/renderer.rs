use egui::text_selection::LabelSelectionState;
use egui::{Context, FontInsert, InsertFontFamily};
use egui_extras::install_image_loaders;
use egui_wgpu::wgpu::{
	CommandEncoder, Device, Queue, StoreOp, SurfaceConfiguration, TextureFormat, TextureView,
};
use egui_wgpu::{Renderer, RendererOptions, ScreenDescriptor, wgpu};
use egui_winit::State;
use std::sync::Arc;
use winit::event::WindowEvent;
use winit::window::Window;

/// clears egui's multi-widget label text selection
///
/// egui only ends a label-selection drag when it observes a pointer release. if
/// that release is missed (for example when the window loses focus or the
/// pointer leaves the window mid-drag), the selection keeps following the
/// pointer and clicking on other text does not reliably stop it. dropping the
/// selection also resets the internal "is dragging" flag that causes this
fn clear_label_selection(ctx: &Context) {
	if let Some(state) = ctx.plugin_opt::<LabelSelectionState>() {
		state.lock().clear_selection();
	}
}

/// stores all state needed to render the egui context using wgpu
pub struct EguiRenderer {
	state: State,
	renderer: Renderer,
	window: Arc<Window>,
	frame_started: bool,
}

impl EguiRenderer {
	pub fn context(&self) -> &Context {
		self.state.egui_ctx()
	}

	pub fn new(
		device: &Device,
		output_color_format: TextureFormat,
		output_depth_format: Option<TextureFormat>,
		msaa_samples: u32,
		window: Arc<Window>,
	) -> EguiRenderer {
		let egui_context = Context::default();

		install_image_loaders(&egui_context);

		Self::replace_fonts(&egui_context);
		Self::add_font(&egui_context);

		let egui_state = egui_winit::State::new(
			egui_context,
			egui::viewport::ViewportId::ROOT,
			&window,
			Some(window.scale_factor() as f32),
			None,
			Some(2 * 1024), // default dimension is 2048
		);
		let egui_renderer = Renderer::new(
			device,
			output_color_format,
			RendererOptions {
				msaa_samples,
				depth_stencil_format: output_depth_format,
				dithering: true,
				..Default::default()
			},
		);

		EguiRenderer {
			state: egui_state,
			renderer: egui_renderer,
			window,
			frame_started: false,
		}
	}

	/// registers when window loses focus / cursor leaves the window to clear the selection
	pub fn handle_input(&mut self, window: &Window, event: &WindowEvent) {
		let _ = self.state.on_window_event(window, event);

		// a drag that is aborted by the window losing focus or the pointer
		// leaving the window will never receive its release event. clear the
		// label selection so it cannot get stuck and follow the pointer
		let aborted = matches!(
			event,
			WindowEvent::Focused(false) | WindowEvent::CursorLeft { .. }
		);
		let pointer_down = self
			.state
			.egui_ctx()
			.input(|input| input.pointer.any_down());
		if aborted && pointer_down {
			clear_label_selection(self.state.egui_ctx());
		}
	}

	pub fn ppp(&mut self, v: f32) {
		self.context().set_pixels_per_point(v);
	}

	/// handles input and starts a egui frame. egui ui functions must be called after this and
	/// before [Self::end_frame_and_draw]
	pub fn begin_frame(&mut self) {
		let raw_input = self.state.take_egui_input(self.window.as_ref());
		let ctx = self.state.egui_ctx();
		ctx.begin_pass(raw_input);

		// a new press always begins a fresh selection gesture. clearing here
		// (rather than waiting for egui's own bookkeeping) makes the previous
		// highlight disappear immediately and recovers from a missed release
		if ctx.input(|input| input.pointer.any_pressed() && !input.modifiers.shift) {
			clear_label_selection(ctx);
		}

		self.frame_started = true;
	}

	/// this must be called after every call to [Self::begin_frame]
	pub fn end_frame_and_draw(
		&mut self,
		device: &Device,
		queue: &Queue,
		encoder: &mut CommandEncoder,
		window_surface_view: &TextureView,
		surface_config: &SurfaceConfiguration,
	) {
		if !self.frame_started {
			panic!("begin_frame must be called before end_frame_and_draw can be called!");
		}

		let screen_descriptor = ScreenDescriptor {
			size_in_pixels: [surface_config.width, surface_config.height],
			pixels_per_point: self.window.as_ref().scale_factor() as f32,
		};

		self.ppp(screen_descriptor.pixels_per_point);

		let mut full_output = self.state.egui_ctx().end_pass();

		self.state
			.handle_platform_output(self.window.as_ref(), full_output.platform_output);

		let clipped_primitives = self
			.state
			.egui_ctx()
			.tessellate(full_output.shapes, self.state.egui_ctx().pixels_per_point());

		#[expect(clippy::iter_over_hash_type)] // Order doesn't matter here
		for (id, image_deltas) in full_output.textures_delta.set.drain() {
			for image_delta in image_deltas {
				self.renderer
					.update_texture(device, queue, id, &image_delta);
			}
		}

		self.renderer.update_buffers(
			device,
			queue,
			encoder,
			&clipped_primitives,
			&screen_descriptor,
		);

		let rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
			color_attachments: &[Some(wgpu::RenderPassColorAttachment {
				view: window_surface_view,
				resolve_target: None,
				ops: egui_wgpu::wgpu::Operations {
					load: egui_wgpu::wgpu::LoadOp::Load,
					store: StoreOp::Store,
				},
				depth_slice: None,
			})],
			depth_stencil_attachment: None,
			timestamp_writes: None,
			label: Some("egui main render pass"),
			occlusion_query_set: None,
			multiview_mask: None,
		});

		self.renderer.render(
			&mut rpass.forget_lifetime(),
			&clipped_primitives,
			&screen_descriptor,
		);

		for x in full_output.textures_delta.free.iter() {
			self.renderer.free_texture(x)
		}

		self.frame_started = false;
	}

	const CLICKUPER_FONT_BYTES: &[u8] = include_bytes!("../../../assets/fonts/Clickuper.ttf");
	const CLICKUPER_FONT_NAME: &str = "Clickuper";

	#[cfg(any(feature = "debug", debug_assertions))]
	const JETBRAINSMONO_FONT_BYTES: &[u8] =
		include_bytes!("../../../assets/fonts/JetBrainsMono-2.304/JetBrainsMono-Regular.ttf");
	#[cfg(any(feature = "debug", debug_assertions))]
	const JETBRAINSMONO_FONT_NAME: &str = "JetBrainsMono";

	// add_font and replace_fonts from <https://github.com/emilk/egui/blob/main/examples/custom_font/src/main.rs>
	fn add_font(ctx: &egui::Context) {
		ctx.add_font(FontInsert::new(
			Self::CLICKUPER_FONT_NAME,
			egui::FontData::from_static(Self::CLICKUPER_FONT_BYTES),
			vec![InsertFontFamily {
				family: egui::FontFamily::Proportional,
				priority: egui::epaint::text::FontPriority::Highest,
			}],
		));

		#[cfg(any(feature = "debug", debug_assertions))]
		ctx.add_font(FontInsert::new(
			Self::JETBRAINSMONO_FONT_NAME,
			egui::FontData::from_static(Self::JETBRAINSMONO_FONT_BYTES),
			vec![InsertFontFamily {
				family: egui::FontFamily::Monospace,
				priority: egui::epaint::text::FontPriority::Highest,
			}],
		));
	}

	fn replace_fonts(ctx: &egui::Context) {
		let mut fonts = egui::FontDefinitions::default();

		fonts.font_data.insert(
			Self::CLICKUPER_FONT_NAME.to_owned(),
			std::sync::Arc::new(egui::FontData::from_static(Self::CLICKUPER_FONT_BYTES)),
		);

		#[cfg(any(feature = "debug", debug_assertions))]
		fonts.font_data.insert(
			Self::JETBRAINSMONO_FONT_NAME.to_owned(),
			std::sync::Arc::new(egui::FontData::from_static(Self::JETBRAINSMONO_FONT_BYTES)),
		);

		fonts
			.families
			.entry(egui::FontFamily::Proportional)
			.or_default()
			.insert(0, Self::CLICKUPER_FONT_NAME.to_owned());

		fonts
			.families
			.entry(egui::FontFamily::Monospace)
			.or_default()
			.push(Self::CLICKUPER_FONT_NAME.to_owned());

		#[cfg(any(feature = "debug", debug_assertions))]
		fonts
			.families
			.entry(egui::FontFamily::Monospace)
			.or_default()
			.insert(0, Self::JETBRAINSMONO_FONT_NAME.to_owned());

		ctx.set_fonts(fonts);
	}
}
