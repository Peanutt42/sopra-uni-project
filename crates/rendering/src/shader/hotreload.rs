use crate::GpuContext;
use crate::shader::{
	BindingSource, ReflectedShaderSource, ShaderReflection, ShaderReflectionError,
	VertexLayoutInfo, create_pipeline, resolve_bindings,
};
use notify_debouncer_full::{
	DebounceEventResult, Debouncer, RecommendedCache,
	notify::{self, RecommendedWatcher},
};
use sphynx_logging::{error, info};
use sphynx_wesl_include as _;
use std::cell::{Ref, RefCell};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc::{self, TryRecvError};
use std::time::Duration;
use wgpu::{BindGroupLayout, BlendState, Device, RenderPass, RenderPipeline, TextureFormat};

/// WESL module loaded from disk at runtime. enables hot-reload in debug builds
pub struct ShaderSourceDesc {
	dir: String,
	module: String,
}
impl ShaderSourceDesc {
	pub fn new(dir: String, module: String) -> Self {
		Self { dir, module }
	}
}

/// creates a [`ShaderBuilder`] from a WESL module
///
/// in hot-reload builds this watches the module on disk, in normal builds the WESL is compiled
/// and embedded at compile time
#[macro_export]
macro_rules! wesl_builder {
	($shader_root_dir:expr, $shader_module_name:expr) => {{
		$crate::ShaderBuilder::new(
			::std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
				.join($shader_root_dir)
				.to_string_lossy()
				.into_owned(),
			$shader_module_name,
		)
		.label($shader_module_name)
	}};
}

/// a shader based on wgsl shader code that checks when the referenced file change and then hot-reloads
pub struct Shader {
	shader_dir: PathBuf,
	module: String,
	package_dirs: HashSet<PathBuf>,
	vertex_layout: VertexLayoutInfo,
	instance_layout: Option<VertexLayoutInfo>,
	bindings: Vec<Option<BindGroupLayout>>,
	blend: Option<BlendState>,
	label: Option<String>,
	swapchain_texture_view_format: TextureFormat,
	device: Device,
	render_pipeline: RefCell<RenderPipeline>,
	reflection: RefCell<ShaderReflection>,
	hot_reload_receiver: mpsc::Receiver<DebounceEventResult>,
	/// RefCell so that if the shader imports a new package, the file watcher can watch that too
	hot_reload_file_watcher: RefCell<Debouncer<RecommendedWatcher, RecommendedCache>>,
}
impl Shader {
	/// creates a hot-reload shader from already-compiled parts. used by [`ShaderBuilder`]
	#[allow(clippy::too_many_arguments)]
	pub(crate) fn from_wesl_parts(
		shader_root_dir: &str,
		module: &str,
		package_dirs: Vec<PathBuf>,
		source: ReflectedShaderSource<'_>,
		vertex_layout: VertexLayoutInfo,
		instance_layout: Option<VertexLayoutInfo>,
		bindings: Vec<Option<BindGroupLayout>>,
		blend: Option<BlendState>,
		label: Option<String>,
		device: &Device,
		swapchain_texture_view_format: TextureFormat,
	) -> Result<Self, ShaderReflectionError> {
		let label_str = label.as_deref().or(Some(module));
		let binding_refs = bindings
			.iter()
			.map(|binding| binding.as_ref())
			.collect::<Vec<_>>();
		let pipeline = create_pipeline(
			&source,
			vertex_layout.clone(),
			instance_layout.clone(),
			label_str,
			&binding_refs,
			blend,
			device,
			swapchain_texture_view_format,
		)?;
		let reflection = source.into_reflection();

		let (tx, rx) = mpsc::channel::<DebounceEventResult>();
		let mut watcher =
			notify_debouncer_full::new_debouncer(Duration::from_millis(100), None, tx)
				.expect("failed to create a shader hotreload file watcher");
		for package_dir in &package_dirs {
			watcher
				.watch(package_dir, notify::RecursiveMode::Recursive)
				.expect("failed to watch files for shader hotreloading");
		}

		Ok(Self {
			shader_dir: std::path::Path::new(shader_root_dir).to_path_buf(),
			module: module.to_string(),
			vertex_layout,
			instance_layout,
			package_dirs: package_dirs.into_iter().collect(),
			label,
			bindings,
			blend,
			swapchain_texture_view_format,
			device: device.clone(),
			render_pipeline: RefCell::new(pipeline),
			reflection: RefCell::new(reflection),
			hot_reload_receiver: rx,
			hot_reload_file_watcher: RefCell::new(watcher),
		})
	}

	/// binds the shader to the renderpass
	pub fn bind<'a>(&'a self, renderpass: &'_ mut RenderPass<'a>) {
		self.try_recompile_shader_pipeline();

		// the .clone() is a shallow clone of the renderpipeline handle
		renderpass.set_pipeline(&self.render_pipeline.borrow().clone());
	}

	pub fn label(&self) -> Option<&str> {
		self.label.as_deref()
	}

	/// reflected vertex inputs and uniform layouts from the current shader source
	pub fn reflection(&self) -> Ref<'_, ShaderReflection> {
		self.reflection.borrow()
	}

	/// bind group layouts the pipeline was created with
	pub fn bind_group_layouts(&self) -> &[Option<BindGroupLayout>] {
		&self.bindings
	}

	/// checks if the file watcher sent any file events and recompiles if any referenced files by
	/// this shader have changed
	fn try_recompile_shader_pipeline(&self) {
		if self.shader_dir.as_os_str().is_empty() {
			return;
		}
		loop {
			match self.hot_reload_receiver.try_recv() {
				Ok(events) => match events {
					Ok(events) => {
						let should_reload = events.into_iter().any(|e| {
							e.kind.is_create()
								|| e.kind.is_modify()
								|| e.kind.is_remove()
								|| e.kind.is_other()
						});
						if should_reload {
							break;
						}
					}
					Err(errors) => error!(
						Rendering,
						"error(s) with shader hotreloading notification event handler:\n{}",
						errors
							.into_iter()
							.map(|e| e.to_string())
							.collect::<Vec<_>>()
							.join("\n")
					),
				},
				Err(TryRecvError::Disconnected) => {
					error!(
						Rendering,
						"the shader hot-reload file watcher for `{}` must have shutdown too soon or crashed",
						self.module
					);
					return;
				}
				Err(TryRecvError::Empty) => return,
			}
		}

		// drain out all other events, since we already decided to hot-reload
		while self.hot_reload_receiver.try_recv().is_ok() {}

		match sphynx_wesl::compile_module(&self.shader_dir, &self.module) {
			Ok(compiled) => {
				let sphynx_wesl::CompiledShader {
					wgsl_code,
					package_dirs,
					..
				} = compiled;
				for package_dir in &package_dirs {
					if !self.package_dirs.contains(package_dir) {
						self.hot_reload_file_watcher
							.borrow_mut()
							.watch(package_dir, notify::RecursiveMode::Recursive)
							.expect("failed to watch new referenced dir");
					}
				}

				let bindings = self.bindings.iter().map(|b| b.as_ref()).collect::<Vec<_>>();
				let reload =
					(|| -> Result<(RenderPipeline, ShaderReflection), ShaderReflectionError> {
						let source = ReflectedShaderSource::from_wgsl(wgsl_code)?;
						let pipeline = create_pipeline(
							&source,
							self.vertex_layout.clone(),
							self.instance_layout.clone(),
							self.label.as_deref(),
							&bindings,
							self.blend,
							&self.device,
							self.swapchain_texture_view_format,
						)?;
						let reflection = source.into_reflection();
						reflection
							.validate_uniform_layout_compatibility(&self.reflection.borrow())?;
						Ok((pipeline, reflection))
					})();

				match reload {
					Ok((pipeline, reflection)) => {
						info!(Rendering, "hot-reloaded shader `{}`", self.module);
						*self.render_pipeline.borrow_mut() = pipeline;
						*self.reflection.borrow_mut() = reflection;
					}
					Err(error) => {
						error!(
							Rendering,
							"failed to hot-reload shader `{}`, keeping the previous version: {error}",
							self.module
						);
					}
				}
			}
			Err(e) => {
				error!(
					Rendering,
					"failed to hot-reload shader `{}`, keeping the previous version: {e}",
					self.module
				);
			}
		}
	}
}

pub fn build_shader(
	source: ShaderSourceDesc,
	label: Option<String>,
	vertex_layout: VertexLayoutInfo,
	instance_layout: Option<VertexLayoutInfo>,
	bindings: Vec<(String, BindingSource)>,
	blend: Option<BlendState>,
	gpu_context: &GpuContext,
) -> Result<Shader, ShaderReflectionError> {
	let dir = &source.dir;
	let module = &source.module;
	let compiled = sphynx_wesl::compile_module(std::path::Path::new(dir), module)
		.map_err(ShaderReflectionError::Parse)?;
	let sphynx_wesl::CompiledShader {
		wgsl_code,
		package_dirs,
		..
	} = compiled;
	let source = ReflectedShaderSource::from_wgsl(wgsl_code)?;
	let resolved_bindings = resolve_bindings(source.reflection(), &bindings, gpu_context)?;

	Shader::from_wesl_parts(
		dir,
		module,
		package_dirs,
		source,
		vertex_layout,
		instance_layout,
		resolved_bindings,
		blend,
		label,
		gpu_context.device(),
		gpu_context.target_format(),
	)
}
