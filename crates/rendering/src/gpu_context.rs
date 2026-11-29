use crate::{
	BindGroupHandle, Mesh, Shader, UniformBufferHandle,
	instance_buffer::InstanceBuffer,
	instance_data::Model_InstanceData,
	resource::{BindGroupResource, Handle, ResourceRegistry},
	uniform_buffer::UniformBufferResource,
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

	/// format the game should render to (always an sRGB view format).
	pub fn target_format(&self) -> TextureFormat {
		self.target_format
	}

	pub fn depth_format(&self) -> TextureFormat {
		self.depth_format
	}

	pub fn register_shader(&mut self, shader: Shader) -> Handle<Shader> {
		self.resources.insert_shader(shader)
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

	/// update the CPU-side instance data and uploads it to the GPU buffer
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

	/// registers a uniform buffer from plain bytes. The buffer lives in the
	/// engine registry, so the game only needs to keep the returned handle.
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
	/// the data passed to [Self::register_uniform_buffer].
	pub fn set_uniform_data(&mut self, handle: UniformBufferHandle, data: &[u8]) {
		self.resources
			.uniform_buffer(handle)
			.expect(
				"invalid uniform buffer handle: resource was removed or belongs to another registry",
			)
			.update(data, &self.queue);
	}
}
