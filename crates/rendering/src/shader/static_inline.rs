use crate::instance_data::InstanceData;
use crate::shader::{
	BindingSource, ReflectedShaderSource, ShaderReflection, VertexLayoutInfo, create_pipeline,
	resolve_bindings,
};
use crate::vertex::Vertex;
use crate::{GpuContext, ShaderReflectionError};
use std::borrow::Cow;
use std::cell::{Ref, RefCell};
use wgpu::{BindGroupLayout, BlendState, Device, RenderPass, RenderPipeline, TextureFormat};

/// precompiled WGSL, typically from `include_wesl!`
pub type ShaderSourceDesc = Cow<'static, str>;

/// creates a [`crate::ShaderBuilder`] from a WESL module
///
/// in hot-reload builds this watches the module on disk, in normal builds the WESL is compiled
/// and embedded at compile time
#[macro_export]
macro_rules! wesl_builder {
	($shader_root_dir:expr, $shader_module_name:expr) => {{
		$crate::ShaderBuilder::new($crate::sphynx_wesl_include::include_wesl!(
			$shader_root_dir,
			$shader_module_name
		))
		.label($shader_module_name)
	}};
}

/// a shader based on wgsl shader code
pub struct Shader {
	pipeline: RenderPipeline,
	label: Option<String>,
	reflection: RefCell<ShaderReflection>,
	bindings: Vec<Option<BindGroupLayout>>,
}

impl Shader {
	/// creates a shader from already-built pipeline parts. used by [`ShaderBuilder`]
	pub(crate) fn from_parts(
		pipeline: RenderPipeline,
		label: Option<String>,
		reflection: ShaderReflection,
		bindings: Vec<Option<BindGroupLayout>>,
	) -> Self {
		Self {
			pipeline,
			label,
			reflection: RefCell::new(reflection),
			bindings,
		}
	}

	/// creates a shader from wgsl shader code
	pub fn from_str<V: Vertex>(
		shader_code: &str,
		instance_layout: Option<VertexLayoutInfo>,
		label: Option<&str>,
		bindings: &[Option<&BindGroupLayout>],
		device: &Device,
		swapchain_texture_view_format: TextureFormat,
	) -> Self {
		Self::new(
			Cow::Borrowed(shader_code),
			V::desc_with_names(),
			instance_layout,
			label,
			bindings,
			device,
			swapchain_texture_view_format,
		)
	}

	/// same as [Self::from_str] but with instanced with [InstanceData]
	pub fn from_str_instanced<V: Vertex, I: InstanceData>(
		shader_code: &str,
		label: Option<&str>,
		bindings: &[Option<&BindGroupLayout>],
		device: &Device,
		swapchain_texture_view_format: TextureFormat,
	) -> Self {
		Self::from_str::<V>(
			shader_code,
			Some(I::desc_with_names()),
			label,
			bindings,
			device,
			swapchain_texture_view_format,
		)
	}

	pub fn new<'a>(
		shader_source: Cow<'a, str>,
		vertex_layout: VertexLayoutInfo,
		instance_layout: Option<VertexLayoutInfo>,
		label: Option<&str>,
		bindings: &[Option<&BindGroupLayout>],
		device: &Device,
		swapchain_texture_view_format: TextureFormat,
	) -> Self {
		assert!(
			swapchain_texture_view_format.is_srgb(),
			"the texture view of the swapchain texture should always be srgb, we dont apply gamma correction ourselves"
		);

		let owned_bindings = bindings
			.iter()
			.map(|binding| binding.cloned())
			.collect::<Vec<_>>();
		let binding_refs = owned_bindings
			.iter()
			.map(|binding| binding.as_ref())
			.collect::<Vec<_>>();
		let source = ReflectedShaderSource::from_wgsl(shader_source).unwrap_or_else(|error| {
			panic!(
				"failed to create shader `{}`: {error}",
				label.unwrap_or("unnamed")
			)
		});
		let pipeline = create_pipeline(
			&source,
			vertex_layout,
			instance_layout,
			label,
			&binding_refs,
			None,
			device,
			swapchain_texture_view_format,
		)
		.unwrap_or_else(|error| {
			panic!(
				"failed to create shader `{}`: {error}",
				label.unwrap_or("unnamed")
			)
		});
		let reflection = source.into_reflection();

		Self {
			pipeline,
			label: label.map(str::to_string),
			reflection: RefCell::new(reflection),
			bindings: owned_bindings,
		}
	}

	pub fn label(&self) -> Option<&str> {
		self.label.as_deref()
	}

	/// reflected vertex inputs and uniform layouts from the shader source
	pub fn reflection(&self) -> Ref<'_, ShaderReflection> {
		self.reflection.borrow()
	}

	/// bind group layouts the pipeline was created with
	pub fn bind_group_layouts(&self) -> &[Option<BindGroupLayout>] {
		&self.bindings
	}

	/// binds the shader to the renderpass
	pub fn bind<'a>(&'a self, renderpass: &'_ mut RenderPass<'a>) {
		renderpass.set_pipeline(&self.pipeline);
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
	let source = ReflectedShaderSource::from_wgsl(source)?;
	let resolved_bindings = resolve_bindings(source.reflection(), &bindings, gpu_context)?;
	let binding_refs = resolved_bindings
		.iter()
		.map(|binding| binding.as_ref())
		.collect::<Vec<_>>();

	let pipeline = create_pipeline(
		&source,
		vertex_layout.clone(),
		instance_layout.clone(),
		label.as_deref(),
		&binding_refs,
		blend,
		gpu_context.device(),
		gpu_context.target_format(),
	)?;
	let reflection = source.into_reflection();

	Ok(Shader::from_parts(
		pipeline,
		label,
		reflection,
		resolved_bindings,
	))
}
