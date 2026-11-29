use crate::{
	shader::ReflectedUniform,
	uniform_pack::{UniformPackData, UniformPackError, UniformValue},
};
use std::{marker::PhantomData, num::NonZeroU64};
use wgpu::{
	BindGroup, BindGroupDescriptor, BindGroupEntry, BindGroupLayout, BindGroupLayoutDescriptor,
	BindGroupLayoutEntry, BindingType, Buffer, BufferBindingType, BufferUsages, Device, Queue,
	RenderPass, ShaderStages,
	util::{BufferInitDescriptor, DeviceExt},
};

/// a uniform buffer whose data is plain bytes, so it can live in the engine
/// registry without depending on a game-defined type's drop glue
pub struct UniformBufferResource {
	buffer: Buffer,
	bind_group: BindGroup,
	bind_group_layout: BindGroupLayout,
	size: u64,
	pack: Option<UniformPackData>,
}
impl UniformBufferResource {
	pub(crate) fn new(
		data: &[u8],
		stages: ShaderStages,
		label: Option<&str>,
		device: &Device,
	) -> Self {
		Self::new_inner(data, stages, label, device, None)
	}

	/// creates a zero-initialized buffer from reflected uniform field offsets and size
	pub(crate) fn new_pack(
		uniform: &ReflectedUniform,
		label: Option<&str>,
		device: &Device,
	) -> Self {
		let pack = UniformPackData::new(uniform);
		let data = pack.data().to_vec();
		Self::new_inner(&data, uniform.visibility, label, device, Some(pack))
	}

	fn new_inner(
		data: &[u8],
		stages: ShaderStages,
		label: Option<&str>,
		device: &Device,
		pack: Option<UniformPackData>,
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
					min_binding_size: NonZeroU64::new(data.len() as u64),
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
			pack,
		}
	}

	pub(crate) fn set_fields(
		&mut self,
		fields: &[(&str, UniformValue)],
	) -> Result<(), UniformPackError> {
		self.pack
			.as_mut()
			.ok_or(UniformPackError::NotPacked)?
			.set_fields(fields)
	}

	pub(crate) fn upload(&self, queue: &Queue) {
		let data = self
			.pack
			.as_ref()
			.expect("cannot upload a non-packed uniform buffer by field names")
			.data();
		assert_eq!(
			data.len() as u64,
			self.size,
			"uniform pack data size does not match the registered buffer"
		);
		queue.write_buffer(&self.buffer, 0, data);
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

	pub(crate) fn size(&self) -> u64 {
		self.size
	}

	pub(crate) fn bind_group(&self) -> &BindGroup {
		&self.bind_group
	}
}

/// typed uniform buffer for engine-owned uniform values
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

	/// the bind group itself, for registering with [crate::GpuContext]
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
