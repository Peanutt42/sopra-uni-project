use crate::instance_buffer::InstanceBuffer;
use crate::instance_data::InstanceData;
use crate::shader::VERTEX_BUFFER_BIND_SLOT;
use crate::vertex::Vertex;
use wgpu::{
	Buffer, BufferUsages, Device, IndexFormat, RenderPass,
	util::{BufferInitDescriptor, DeviceExt},
};

/// stores the wgpu buffers storing the 3D Model gpu buffer
pub struct Mesh {
	vertex_buffer: Buffer,
	vertex_count: u32,
	/// index buffer + index count
	index_buffer: Option<(Buffer, u32)>,
}

impl Mesh {
	pub fn with_vertices<V: Vertex>(
		vertices: &[V],
		indices: Option<&[u32]>,
		device: &Device,
	) -> Self {
		Self::new(
			bytemuck::cast_slice(vertices),
			vertices.len() as u32,
			indices,
			device,
		)
	}

	pub fn new(
		vertices: &[u8],
		vertex_count: u32,
		indices: Option<&[u32]>,
		device: &Device,
	) -> Self {
		let vertex_buffer = device.create_buffer_init(&BufferInitDescriptor {
			label: Some("Vertex Buffer"),
			contents: vertices,
			usage: BufferUsages::VERTEX,
		});

		let index_buffer = indices.map(|indices| {
			let buffer = device.create_buffer_init(&BufferInitDescriptor {
				label: Some("Index Buffer"),
				contents: bytemuck::cast_slice(indices),
				usage: BufferUsages::INDEX,
			});
			let index_count = indices.len() as u32;
			(buffer, index_count)
		});

		Self {
			vertex_buffer,
			vertex_count,
			index_buffer,
		}
	}

	/// draws one instance using bound shader to renderpass
	pub fn draw<'a>(&'a self, renderpass: &'_ mut RenderPass<'a>) {
		self.bind(renderpass);

		match &self.index_buffer {
			Some((_index_buffer, index_count)) => {
				renderpass.draw_indexed(0..(*index_count), 0, 0..1)
			}
			None => renderpass.draw(0..self.vertex_count, 0..1),
		}
	}

	/// same as [Self::draw] but instanced with [InstanceData]
	pub fn draw_instanced<'a, I: InstanceData>(
		&'a self,
		instance_buffer: &'a InstanceBuffer<I>,
		renderpass: &'_ mut RenderPass<'a>,
	) {
		self.bind(renderpass);
		instance_buffer.bind(renderpass);
		match &self.index_buffer {
			Some((_index_buffer, index_count)) => renderpass.draw_indexed(
				0..(*index_count),
				0,
				0..instance_buffer.instances.len() as u32,
			),
			None => renderpass.draw(
				0..self.vertex_count,
				0..instance_buffer.instances.len() as u32,
			),
		}
	}

	fn bind<'a>(&'a self, renderpass: &'_ mut RenderPass<'a>) {
		renderpass.set_vertex_buffer(VERTEX_BUFFER_BIND_SLOT, self.vertex_buffer.slice(..));
		if let Some((index_buffer, _index_count)) = &self.index_buffer {
			renderpass.set_index_buffer(index_buffer.slice(..), IndexFormat::Uint32);
		}
	}
}
