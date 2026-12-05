use crate::{
	shader::ReflectedUniform,
	uniform_pack::{UniformPackData, UniformPackError, UniformValue},
};
use std::num::NonZeroU64;
use wgpu::{
	BindGroup, BindGroupDescriptor, BindGroupEntry, BindGroupLayout, BindGroupLayoutDescriptor,
	BindGroupLayoutEntry, BindingType, Buffer, BufferBindingType, BufferUsages, Device, Queue,
	util::{BufferInitDescriptor, DeviceExt},
};

/// a uniform buffer whose data is plain bytes, so it can live in the engine
/// registry without depending on a game-defined type's drop glue
pub struct UniformBufferResource {
	buffer: Buffer,
	bind_group: BindGroup,
	bind_group_layout: BindGroupLayout,
	size: u64,
	pack: UniformPackData,
}
impl UniformBufferResource {
	/// creates a zero-initialized buffer from reflected uniform field offsets and size
	pub(crate) fn new(uniform: &ReflectedUniform, label: Option<&str>, device: &Device) -> Self {
		let pack = UniformPackData::new(uniform);
		let data = pack.data().to_vec();

		let buffer = device.create_buffer_init(&BufferInitDescriptor {
			label,
			contents: &data,
			usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
		});

		let bind_group_layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
			entries: &[BindGroupLayoutEntry {
				binding: 0,
				visibility: uniform.visibility,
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
		self.pack.set_fields(fields)
	}

	/// only actually writes to gpu if the contents changed (see `UniformPackData::is_dirty`)
	pub(crate) fn upload(&mut self, queue: &Queue) {
		if !self.pack.is_dirty() {
			return;
		}
		self.pack.reset_dirty();

		let data = self.pack.data();
		assert_eq!(
			data.len() as u64,
			self.size,
			"uniform pack data size does not match the registered buffer"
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
