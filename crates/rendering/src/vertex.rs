use std::hash::{Hash, Hasher};

use crate::shader::VertexLayoutInfo;
use sphynx_derive_vertex_attrib::Vertex;
use wgpu::VertexBufferLayout;

/// trait for all vertex types: must be zero-copyable to gpu memory and return their
/// [wgpu::VertexBufferLayout]
pub trait Vertex: bytemuck::Pod + bytemuck::Zeroable {
	/// returns the [wgpu::VertexBufferLayout]
	fn desc() -> VertexBufferLayout<'static>;

	/// returns the layout together with the attribute names needed for shader validation
	fn desc_with_names() -> VertexLayoutInfo;
}

/// Position Color Normal Vertex
#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable, Vertex)]
#[allow(non_camel_case_types)]
pub struct PCN_Vertex {
	pub position: [f32; 3],
	pub color: [f32; 3],
	pub normal: [f32; 3],
}
impl PartialEq for PCN_Vertex {
	fn eq(&self, other: &Self) -> bool {
		self.position.eq(&other.position)
			&& self.color.eq(&other.color)
			&& self.normal.eq(&other.normal)
	}
}
impl Eq for PCN_Vertex {}
impl Hash for PCN_Vertex {
	fn hash<H: Hasher>(&self, state: &mut H) {
		self.position.iter().for_each(|v| v.to_bits().hash(state));
		self.color.iter().for_each(|v| v.to_bits().hash(state));
		self.normal.iter().for_each(|v| v.to_bits().hash(state));
	}
}
