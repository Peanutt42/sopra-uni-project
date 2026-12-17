use crate::{
	BindGroupHandle, GpuContext, InstanceData, Shader, UniformBufferHandle, Vertex,
	shader::{
		BindingSource, ShaderReflectionError, ShaderSourceDesc, VertexLayoutInfo, build_shader,
	},
};
#[cfg(not(all(feature = "hot-reload", not(target_arch = "wasm32"))))]
use std::borrow::Cow;
use wgpu::{BlendComponent, BlendFactor, BlendOperation, BlendState};

/// unified builder for creating shaders
///
/// bind groups are specified by the WGSL uniform name they bind. the builder resolves
/// the reflected `@group` index and assembles the pipeline layout in the correct order
pub struct ShaderBuilder {
	source: ShaderSourceDesc,
	label: Option<String>,
	vertex_layout: VertexLayoutInfo,
	instance_layout: Option<VertexLayoutInfo>,
	bindings: Vec<(String, BindingSource)>,
	blend: Option<BlendState>,
}

impl ShaderBuilder {
	#[cfg(not(all(feature = "hot-reload", not(target_arch = "wasm32"))))]
	pub fn new(source: impl Into<Cow<'static, str>>) -> Self {
		Self {
			source: source.into(),
			label: None,
			vertex_layout: crate::PCN_Vertex::desc_with_names(),
			instance_layout: None,
			bindings: Vec::new(),
			blend: None,
		}
	}

	#[cfg(all(feature = "hot-reload", not(target_arch = "wasm32")))]
	pub fn new(dir: impl Into<String>, module: impl Into<String>) -> Self {
		let module = module.into();
		Self {
			source: ShaderSourceDesc::new(dir.into(), module.clone()),
			label: Some(module),
			vertex_layout: crate::PCN_Vertex::desc_with_names(),
			instance_layout: None,
			bindings: Vec::new(),
			blend: None,
		}
	}

	/// sets a debug label for the shader/pipeline
	pub fn label(mut self, label: impl Into<String>) -> Self {
		self.label = Some(label.into());
		self
	}

	/// sets the vertex buffer layout
	pub fn vertex<V: Vertex>(mut self) -> Self {
		self.vertex_layout = V::desc_with_names();
		self
	}

	/// adds an instance buffer layout
	pub fn instance<I: InstanceData>(mut self) -> Self {
		self.instance_layout = Some(I::desc_with_names());
		self
	}

	/// enables standard alpha blending for this pipeline
	pub fn transparent(mut self) -> Self {
		self.blend = Some(BlendState {
			color: BlendComponent {
				src_factor: BlendFactor::SrcAlpha,
				dst_factor: BlendFactor::OneMinusSrcAlpha,
				operation: BlendOperation::Add,
			},
			alpha: BlendComponent {
				src_factor: BlendFactor::One,
				dst_factor: BlendFactor::OneMinusSrcAlpha,
				operation: BlendOperation::Add,
			},
		});
		self
	}

	/// binds a uniform buffer by the WGSL global name of its uniform
	///
	/// the builder resolves the reflected `@group` slot and places the layout at that index
	pub fn uniform(mut self, name: impl Into<String>, handle: UniformBufferHandle) -> Self {
		self.bindings
			.push((name.into(), BindingSource::Uniform(handle)));
		self
	}

	/// binds an existing bind group by the WGSL global name of the uniform it backs
	pub fn bind_group(mut self, name: impl Into<String>, handle: BindGroupHandle) -> Self {
		self.bindings
			.push((name.into(), BindingSource::BindGroup(handle)));
		self
	}

	/// builds the shader, panicking on reflection or pipeline errors
	pub fn build(self, gpu_context: &GpuContext) -> Shader {
		let label = self.label.clone();
		self.try_build(gpu_context).unwrap_or_else(|error| {
			panic!(
				"failed to create shader `{}`: {error}",
				label.as_deref().unwrap_or("unnamed")
			)
		})
	}

	/// builds the shader
	pub fn try_build(self, gpu_context: &GpuContext) -> Result<Shader, ShaderReflectionError> {
		let ShaderBuilder {
			source,
			label,
			vertex_layout,
			instance_layout,
			bindings,
			blend,
		} = self;

		#[cfg(not(all(feature = "hot-reload", not(target_arch = "wasm32"))))]
		{
			build_shader(
				source,
				label,
				vertex_layout,
				instance_layout,
				bindings,
				blend,
				gpu_context,
			)
		}
		#[cfg(all(feature = "hot-reload", not(target_arch = "wasm32")))]
		{
			build_shader(
				source,
				label,
				vertex_layout,
				instance_layout,
				bindings,
				blend,
				gpu_context,
			)
		}
	}
}
