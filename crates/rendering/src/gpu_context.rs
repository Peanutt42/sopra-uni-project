use crate::{
	BindGroupHandle, Mesh, Shader, ShaderBuilder, ShaderReflection, UniformBufferHandle,
	instance_buffer::InstanceBuffer,
	instance_data::Model_InstanceData,
	resource::{BindGroupResource, Handle, ResourceRegistry},
	uniform_buffer::UniformBufferResource,
	uniform_pack::{UniformPackError, UniformValue},
};
pub use wgpu::ShaderStages;
use wgpu::{BindGroup, BindGroupLayout, Device, Queue, TextureFormat};

/// collection of gpu resources owned by the engine used to share with game on launch
pub struct GpuContext {
	device: Device,
	queue: Queue,
	target_format: TextureFormat,
	depth_format: TextureFormat,
	resources: ResourceRegistry,
}

impl GpuContext {
	pub fn new(
		device: Device,
		queue: Queue,
		target_format: TextureFormat,
		depth_format: TextureFormat,
	) -> Self {
		Self {
			device,
			queue,
			target_format,
			depth_format,
			resources: ResourceRegistry::default(),
		}
	}

	pub fn device(&self) -> &Device {
		&self.device
	}

	pub fn queue(&self) -> &Queue {
		&self.queue
	}

	/// format the game should render to (always an sRGB view format)
	pub fn target_format(&self) -> TextureFormat {
		self.target_format
	}

	pub fn depth_format(&self) -> TextureFormat {
		self.depth_format
	}

	pub fn register_shader(&mut self, shader: Shader) -> Handle<Shader> {
		self.validate_shader_uniform_sizes(&shader);
		self.resources.insert_shader(shader)
	}

	/// builds and registers a shader from a [`ShaderBuilder`]
	pub fn create_shader(&mut self, builder: ShaderBuilder) -> Handle<Shader> {
		let shader = builder.build(self);
		self.register_shader(shader)
	}

	/// fallible version of [`Self::create_shader`]
	pub fn try_create_shader(
		&mut self,
		builder: ShaderBuilder,
	) -> Result<Handle<Shader>, crate::ShaderReflectionError> {
		let shader = builder.try_build(self)?;
		Ok(self.register_shader(shader))
	}

	/// checks reflected uniform sizes against the buffers registered for the shader's bind groups
	fn validate_shader_uniform_sizes(&self, shader: &Shader) {
		let reflection = shader.reflection();
		let layouts = shader.bind_group_layouts();

		for uniform in &reflection.uniforms {
			let Some(layout) = layouts
				.get(uniform.group as usize)
				.and_then(|layout| layout.as_ref())
			else {
				continue;
			};
			let Some(buffer_size) = self
				.resources
				.uniform_buffers()
				.find(|buffer| buffer.layout() == layout)
				.map(|buffer| buffer.size())
			else {
				continue;
			};

			assert!(
				buffer_size >= uniform.size,
				"shader uniform `{}` expects at least {} bytes, but its registered buffer has {} bytes",
				uniform.name,
				uniform.size,
				buffer_size
			);
		}
	}

	pub fn shader(&self, handle: Handle<Shader>) -> &Shader {
		self.resources
			.shader(handle)
			.expect("invalid shader handle: resource was removed or belongs to another registry")
	}

	pub fn shader_mut(&mut self, handle: Handle<Shader>) -> &mut Shader {
		self.resources
			.shader_mut(handle)
			.expect("invalid shader handle: resource was removed or belongs to another registry")
	}

	pub fn remove_shader(&mut self, handle: Handle<Shader>) -> Option<Shader> {
		self.resources.remove_shader(handle)
	}

	pub fn register_mesh(&mut self, mesh: Mesh) -> Handle<Mesh> {
		self.resources.insert_mesh(mesh)
	}

	pub fn mesh(&self, handle: Handle<Mesh>) -> &Mesh {
		self.resources
			.mesh(handle)
			.expect("invalid mesh handle: resource was removed or belongs to another registry")
	}

	pub fn mesh_mut(&mut self, handle: Handle<Mesh>) -> &mut Mesh {
		self.resources
			.mesh_mut(handle)
			.expect("invalid mesh handle: resource was removed or belongs to another registry")
	}

	pub fn remove_mesh(&mut self, handle: Handle<Mesh>) -> Option<Mesh> {
		self.resources.remove_mesh(handle)
	}

	pub fn register_bind_group(
		&mut self,
		bind_group: BindGroup,
		layout: BindGroupLayout,
	) -> Handle<BindGroupResource> {
		self.resources.insert_bind_group(bind_group, layout)
	}

	pub fn bind_group(&self, handle: Handle<BindGroupResource>) -> &BindGroupResource {
		self.resources.bind_group(handle).expect(
			"invalid bind group handle: resource was removed or belongs to another registry",
		)
	}

	pub fn bind_group_mut(&mut self, handle: Handle<BindGroupResource>) -> &mut BindGroupResource {
		self.resources.bind_group_mut(handle).expect(
			"invalid bind group handle: resource was removed or belongs to another registry",
		)
	}

	pub fn remove_bind_group(
		&mut self,
		handle: Handle<BindGroupResource>,
	) -> Option<BindGroupResource> {
		self.resources.remove_bind_group(handle)
	}

	pub fn register_instance_buffer(
		&mut self,
		buffer: InstanceBuffer<Model_InstanceData>,
	) -> Handle<InstanceBuffer<Model_InstanceData>> {
		self.resources.insert_instance_buffer(buffer)
	}

	pub fn instance_buffer(
		&self,
		handle: Handle<InstanceBuffer<Model_InstanceData>>,
	) -> &InstanceBuffer<Model_InstanceData> {
		self.resources.instance_buffer(handle).expect(
			"invalid instance buffer handle: resource was removed or belongs to another registry",
		)
	}

	pub fn instance_buffer_mut(
		&mut self,
		handle: Handle<InstanceBuffer<Model_InstanceData>>,
	) -> &mut InstanceBuffer<Model_InstanceData> {
		self.resources.instance_buffer_mut(handle).expect(
			"invalid instance buffer handle: resource was removed or belongs to another registry",
		)
	}

	pub fn remove_instance_buffer(
		&mut self,
		handle: Handle<InstanceBuffer<Model_InstanceData>>,
	) -> Option<InstanceBuffer<Model_InstanceData>> {
		self.resources.remove_instance_buffer(handle)
	}

	/// update the CPU-side instance data and uploads it to the gpu buffer
	pub fn set_instance_data(
		&mut self,
		handle: Handle<InstanceBuffer<Model_InstanceData>>,
		instances: Vec<Model_InstanceData>,
	) {
		let queue = &self.queue;
		let device = &self.device;
		let buffer = self.resources.instance_buffer_mut(handle).expect(
			"invalid instance buffer handle: resource was removed or belongs to another registry",
		);
		buffer.instances = instances;
		buffer.update(queue, device);
	}

	/// registers a uniform buffer from plain bytes. the buffer lives in the
	/// engine registry, so the game only needs to keep the returned handle
	pub fn register_uniform_buffer(
		&mut self,
		data: &[u8],
		stages: ShaderStages,
		label: Option<&str>,
	) -> (UniformBufferHandle, BindGroupLayout, BindGroupHandle) {
		let buffer = UniformBufferResource::new(data, stages, label, &self.device);
		let bind_group = buffer.bind_group().clone();
		let layout = buffer.layout().clone();
		let uniform_buffer_handle = self.resources.insert_uniform_buffer(buffer);
		let bind_group_handle = self.register_bind_group(bind_group, layout.clone());
		(uniform_buffer_handle, layout, bind_group_handle)
	}

	/// registers a uniform buffer from a reflected WGSL uniform
	///
	/// the returned buffer is zero-initialized and can be updated by field name with
	/// [Self::set_uniform_fields]. its bind group layout uses the size and shader stages
	/// reflected from the shader source
	pub fn register_uniform_pack(
		&mut self,
		source: &str,
		uniform_name: &str,
		label: Option<&str>,
	) -> (UniformBufferHandle, BindGroupHandle) {
		self.try_register_uniform_pack(source, uniform_name, label)
			.unwrap_or_else(|error| panic!("failed to register uniform `{uniform_name}`: {error}"))
	}

	/// fallible version of [Self::register_uniform_pack]
	pub fn try_register_uniform_pack(
		&mut self,
		source: &str,
		uniform_name: &str,
		label: Option<&str>,
	) -> Result<(UniformBufferHandle, BindGroupHandle), UniformPackError> {
		let reflection = ShaderReflection::from_wgsl(source)?;
		let uniform =
			reflection
				.uniform(uniform_name)
				.ok_or_else(|| UniformPackError::MissingUniform {
					name: uniform_name.to_string(),
				})?;
		if uniform.binding != 0 {
			return Err(UniformPackError::UnsupportedBinding {
				name: uniform.name.clone(),
				binding: uniform.binding,
			});
		}

		let buffer = UniformBufferResource::new_pack(uniform, label, &self.device);
		let bind_group = buffer.bind_group().clone();
		let layout = buffer.layout().clone();
		let uniform_handle = self.resources.insert_uniform_buffer(buffer);
		let bind_group_handle = self.register_bind_group(bind_group, layout);
		Ok((uniform_handle, bind_group_handle))
	}

	/// writes typed uniform values into reflected fields and uploads the buffer once
	pub fn set_uniform_fields(
		&mut self,
		handle: UniformBufferHandle,
		fields: &[(&str, UniformValue)],
	) {
		self.try_set_uniform_fields(handle, fields)
			.unwrap_or_else(|error| panic!("failed to pack uniform fields: {error}"));
	}

	/// fallible version of [Self::set_uniform_fields]
	pub fn try_set_uniform_fields(
		&mut self,
		handle: UniformBufferHandle,
		fields: &[(&str, UniformValue)],
	) -> Result<(), UniformPackError> {
		let buffer = self.resources.uniform_buffer_mut(handle).expect(
			"invalid uniform buffer handle: resource was removed or belongs to another registry",
		);
		buffer.set_fields(fields)?;
		buffer.upload(&self.queue);
		Ok(())
	}

	pub fn uniform_layout(&self, handle: UniformBufferHandle) -> &BindGroupLayout {
		self.resources
			.uniform_buffer(handle)
			.expect(
				"invalid uniform buffer handle: resource was removed or belongs to another registry",
			)
			.layout()
	}

	pub fn uniform_bind_group(&self, handle: UniformBufferHandle) -> &BindGroup {
		self.resources
			.uniform_buffer(handle)
			.expect(
				"invalid uniform buffer handle: resource was removed or belongs to another registry",
			)
			.bind_group()
	}

	/// updates the uniform buffer contents. `data` must have the same size as
	/// the data passed to [Self::register_uniform_buffer]
	pub fn set_uniform_data(&mut self, handle: UniformBufferHandle, data: &[u8]) {
		self.resources
			.uniform_buffer(handle)
			.expect(
				"invalid uniform buffer handle: resource was removed or belongs to another registry",
			)
			.update(data, &self.queue);
	}
}
