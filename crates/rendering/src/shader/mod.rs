use crate::{BindGroupHandle, GpuContext, UniformBufferHandle, depth_texture::DepthTexture};
use std::borrow::Cow;
use wgpu::{
	BindGroupLayout, BlendState, ColorTargetState, ColorWrites, CompareFunction, DepthBiasState,
	DepthStencilState, Device, Face, FragmentState, MultisampleState, PipelineCompilationOptions,
	PipelineLayoutDescriptor, PrimitiveState, RenderPipeline, RenderPipelineDescriptor,
	ShaderModuleDescriptor, ShaderSource, StencilState, TextureFormat, VertexBufferLayout,
	VertexState,
};

mod builder;
mod reflection;
mod source;

pub use builder::ShaderBuilder;
pub use reflection::{
	ReflectedUniform, ReflectedUniformField, ReflectedVertexAttribute, ReflectedVertexInput,
	ResolvedVertexLayout, ResolvedVertexLayouts, ShaderReflection, ShaderReflectionError,
	ShaderValidationError, UniformFieldType,
};
pub(crate) use source::ReflectedShaderSource;

// suppress cargo unused, since hot-reload on wasm is not possible
#[cfg(all(feature = "hot-reload", target_arch = "wasm32"))]
use sphynx_wesl as _;

#[cfg(not(all(feature = "hot-reload", not(target_arch = "wasm32"))))]
pub mod static_inline;
#[cfg(not(all(feature = "hot-reload", not(target_arch = "wasm32"))))]
pub use static_inline::{Shader, ShaderSourceDesc, build_shader};

#[cfg(all(feature = "hot-reload", not(target_arch = "wasm32")))]
pub mod hotreload;
#[cfg(all(feature = "hot-reload", not(target_arch = "wasm32")))]
pub use hotreload::{Shader, ShaderSourceDesc, build_shader};

pub const VERTEX_BUFFER_BIND_SLOT: u32 = 0;
pub const INSTANCE_BUFFER_BIND_SLOT: u32 = 1;
pub(crate) const VERTEX_ENTRY_POINT: &str = "vs_main";

/// a vertex layout together with the names of its attributes, in the same order
///
/// names come from the Rust struct fields (matrix fields contribute `field_column` names) and
/// are matched against the WGSL vertex input members during pipeline creation
#[derive(Debug, Clone)]
pub struct VertexLayoutInfo {
	pub layout: VertexBufferLayout<'static>,
	pub attribute_names: &'static [&'static str],
}

/// creates a shader pipeline from WGSL that has already been reflected
/// this is used by both static_inline and hotreload
#[allow(clippy::too_many_arguments)]
pub(crate) fn create_pipeline(
	source: &ReflectedShaderSource<'_>,
	vertex_layout: VertexLayoutInfo,
	instance_layout: Option<VertexLayoutInfo>,
	label: Option<&str>,
	bindings: &[Option<&BindGroupLayout>],
	blend: Option<BlendState>,
	device: &Device,
	swapchain_texture_view_format: TextureFormat,
) -> Result<RenderPipeline, ShaderValidationError> {
	let reflection = source.reflection();
	let resolved_layouts =
		reflection.resolve_vertex_layouts(&vertex_layout, instance_layout.as_ref())?;
	reflection.validate_bind_groups(bindings)?;

	let shader_module = device.create_shader_module(ShaderModuleDescriptor {
		label,
		source: ShaderSource::Wgsl(Cow::Borrowed(source.wgsl())),
	});

	let pipeline_layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
		label: None,
		bind_group_layouts: bindings,
		immediate_size: 0,
	});

	let vertex_layout = resolved_layouts.vertex.as_wgpu();
	let mut vertex_buffers = vec![Some(vertex_layout)];
	if let Some(instance_layout) = resolved_layouts.instance.as_ref() {
		vertex_buffers.push(Some(instance_layout.as_wgpu()));
	}

	let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
		label,
		layout: Some(&pipeline_layout),
		vertex: VertexState {
			module: &shader_module,
			entry_point: Some(VERTEX_ENTRY_POINT),
			buffers: &vertex_buffers,
			compilation_options: PipelineCompilationOptions::default(),
		},
		fragment: Some(FragmentState {
			module: &shader_module,
			entry_point: Some("fs_main"),
			targets: &[Some(ColorTargetState {
				format: swapchain_texture_view_format,
				blend,
				write_mask: ColorWrites::ALL,
			})],
			compilation_options: PipelineCompilationOptions::default(),
		}),
		primitive: PrimitiveState {
			cull_mode: Some(Face::Back),
			..Default::default()
		},
		depth_stencil: Some(DepthStencilState {
			format: DepthTexture::FORMAT,
			depth_write_enabled: Some(true),
			depth_compare: Some(CompareFunction::Less),
			stencil: StencilState::default(),
			bias: DepthBiasState::default(),
		}),
		multisample: MultisampleState::default(),
		multiview_mask: None,
		cache: None,
	});

	Ok(pipeline)
}

pub enum BindingSource {
	Uniform(UniformBufferHandle),
	BindGroup(BindGroupHandle),
}

pub fn resolve_bindings(
	reflection: &ShaderReflection,
	requested_bindings: &[(String, BindingSource)],
	gpu_context: &GpuContext,
) -> Result<Vec<Option<BindGroupLayout>>, ShaderReflectionError> {
	let max_group = reflection.uniforms.iter().map(|u| u.group as usize).max();
	let mut bindings: Vec<Option<BindGroupLayout>> = match max_group {
		Some(max_group) => vec![None; max_group + 1],
		None => Vec::new(),
	};

	for (name, source) in requested_bindings {
		let uniform = reflection
			.uniform(name)
			.ok_or_else(|| ShaderReflectionError::UnknownUniform { name: name.clone() })?;
		let group = uniform.group as usize;
		if group >= bindings.len() {
			bindings.resize(group + 1, None);
		}
		let layout = match source {
			BindingSource::Uniform(handle) => gpu_context.uniform_layout(*handle).clone(),
			BindingSource::BindGroup(handle) => gpu_context.bind_group(*handle).layout.clone(),
		};
		bindings[group] = Some(layout);
	}

	Ok(bindings)
}
