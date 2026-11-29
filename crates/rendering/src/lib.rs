mod camera;
mod depth_texture;
mod draw_command;
mod gpu_context;
mod instance_buffer;
mod instance_data;
mod mesh;
mod model;
mod renderer;
mod resource;
mod shader;
mod transform;
mod uniform_buffer;
mod uniform_pack;
mod vertex;

pub use camera::{Camera, Projection};
pub use draw_command::{DrawCommand, DrawQueue};
pub use gpu_context::{GpuContext, ShaderStages};
pub use instance_buffer::InstanceBuffer;
pub use instance_data::{InstanceData, Model_InstanceData};
pub use mesh::Mesh;
pub use model::{ModelBounds, load_centered_obj_model, load_obj_model};
pub use renderer::{CreateRendererError, CreateRendererResult, Renderer};
pub use resource::{BindGroupResource, Handle};
pub use shader::{
	ReflectedUniform, ReflectedUniformField, ReflectedVertexAttribute, ReflectedVertexInput,
	ResolvedVertexLayout, ResolvedVertexLayouts, Shader, ShaderBuilder, ShaderReflection,
	ShaderReflectionError, ShaderValidationError, UniformFieldType, VertexLayoutInfo,
};

// re-exports
pub use sphynx_wesl_include;
pub use transform::Transform;
pub use uniform_buffer::{UniformBuffer, UniformBufferResource};
pub use uniform_pack::{UniformPackError, UniformValue};
pub use vertex::{PCN_Vertex, Vertex};

pub type ShaderHandle = Handle<Shader>;
pub type MeshHandle = Handle<Mesh>;
pub type BindGroupHandle = Handle<BindGroupResource>;
pub type InstanceBufferHandle = Handle<InstanceBuffer<Model_InstanceData>>;
pub type UniformBufferHandle = Handle<UniformBufferResource>;

#[cfg(all(feature = "hot-reload", target_arch = "wasm32"))]
compile_error!("The `hot-reload` feature is not supported on web (WASM).");
