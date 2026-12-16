use crate::shader::VertexLayoutInfo;
use cgmath::{Matrix3, Matrix4};
use sphynx_derive_vertex_attrib::InstanceData;
use wgpu::VertexBufferLayout;

/// trait for all InstanceData types: must be zero-copyable to gpu memory and return their
/// [wgpu::VertexBufferLayout]
pub trait InstanceData: bytemuck::Pod + bytemuck::Zeroable + PartialEq {
	/// returns the [wgpu::VertexBufferLayout]
	fn desc() -> VertexBufferLayout<'static>;

	/// returns the layout together with the attribute names needed for shader validation
	fn desc_with_names() -> VertexLayoutInfo;
}

/// gpu memory buffer layout of a single instances data: both model matrix as well as rotation matrix
#[repr(C)]
#[derive(Copy, Clone, PartialEq, bytemuck::Pod, bytemuck::Zeroable, InstanceData)]
#[allow(non_camel_case_types)]
pub struct Model_InstanceData {
	pub model: [[f32; 4]; 4],
	pub rotation: [[f32; 3]; 3],
	pub color: [f32; 4],
}
impl Model_InstanceData {
	pub fn new(model: Matrix4<f32>, rotation: Matrix3<f32>) -> Self {
		Self {
			model: model.into(),
			rotation: rotation.into(),
			color: [1.0; 4],
		}
	}

	pub fn with_color(mut self, color: [f32; 4]) -> Self {
		self.color = color;
		self
	}
}
