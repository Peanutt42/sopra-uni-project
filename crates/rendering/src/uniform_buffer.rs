use std::marker::PhantomData;
use wgpu::{
	BindGroup, BindGroupDescriptor, BindGroupEntry, BindGroupLayout, BindGroupLayoutDescriptor,
	BindGroupLayoutEntry, BindingType, Buffer, BufferBindingType, BufferUsages, Device, Queue,
	RenderPass, ShaderStages,
	util::{BufferInitDescriptor, DeviceExt},
};

/// a uniform buffer whose data is plain bytes, so it can live in the engine
/// registry without depending on a game-defined type's drop glue.
pub struct UniformBufferResource {
	buffer: Buffer,
	bind_group: BindGroup,
	bind_group_layout: BindGroupLayout,
	size: u64,
}
impl UniformBufferResource {
	pub(crate) fn new(
		data: &[u8],
		stages: ShaderStages,
		label: Option<&str>,
		device: &Device,
	) -> Self {
		let buffer = device.create_buffer_init(&BufferInitDescriptor {
			label,
			contents: data,
			usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
		});

		let bind_group_layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
			entries: &[BindGroupLayoutEntry {
				binding: 0,
				visibility: stages,
				ty: BindingType::Buffer {
					ty: BufferBindingType::Uniform,
					has_dynamic_offset: false,
					min_binding_size: None,
				},
				count: None,
			}],
			label: None,
		});

		let bind_group = device.create_bind_group(&BindGroupDescriptor {
			layout: &bind_group_layout,
			entries: &[BindGroupEntry {
				binding: 0,
				resource: buffer.as_entire_binding(),
			}],
			label: None,
		});

		Self {
			buffer,
			bind_group,
			bind_group_layout,
			size: data.len() as u64,
		}
	}

	pub(crate) fn update(&self, data: &[u8], queue: &Queue) {
		assert_eq!(
			data.len() as u64,
			self.size,
			"uniform buffer data size does not match the registered buffer"
		);
		queue.write_buffer(&self.buffer, 0, data);
	}

	pub(crate) fn layout(&self) -> &BindGroupLayout {
		&self.bind_group_layout
	}

	pub(crate) fn bind_group(&self) -> &BindGroup {
		&self.bind_group
	}
}

/// Typed uniform buffer for engine-owned uniform values.
pub struct UniformBuffer<T: bytemuck::Pod + bytemuck::Zeroable> {
	raw: UniformBufferResource,
	phantom: PhantomData<T>,
}

impl<T> UniformBuffer<T>
where
	T: bytemuck::Pod + bytemuck::Zeroable,
{
	#[allow(unused)]
	pub fn for_vertex(data: T, label: Option<&str>, device: &Device) -> Self {
		Self::new(data, ShaderStages::VERTEX, label, device)
	}
	pub fn for_fragment(data: T, label: Option<&str>, device: &Device) -> Self {
		Self::new(data, ShaderStages::FRAGMENT, label, device)
	}
	pub fn for_vertex_and_fragment(data: T, label: Option<&str>, device: &Device) -> Self {
		Self::new(data, ShaderStages::VERTEX_FRAGMENT, label, device)
	}

	pub fn new(data: T, stages: ShaderStages, label: Option<&str>, device: &Device) -> Self {
		Self {
			raw: UniformBufferResource::new(bytemuck::bytes_of(&data), stages, label, device),
			phantom: PhantomData,
		}
	}

	pub fn get_binding(&self) -> &BindGroupLayout {
		self.raw.layout()
	}

	/// The bind group itself, for registering with [crate::Gpu].
	pub fn bind_group(&self) -> &BindGroup {
		self.raw.bind_group()
	}

	/// only actually updates when the queue is submitted with [wgpu::Queue::submit]
	pub fn update(&self, data: T, queue: &Queue) {
		self.raw.update(bytemuck::bytes_of(&data), queue);
	}

	/// binds the uniform buffer to a shader
	pub fn bind<'a>(&'a self, bind_group: u32, renderpass: &'_ mut RenderPass<'a>) {
		renderpass.set_bind_group(bind_group, self.raw.bind_group(), &[]);
	}
}
