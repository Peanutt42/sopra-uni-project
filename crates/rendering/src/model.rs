use crate::{Mesh, vertex::PCN_Vertex};
use cgmath::Vector3;
use serde::{Deserialize, Serialize};
use std::io::BufRead;
use thiserror::Error;
use wgpu::Device;

#[derive(Debug, Error)]
pub enum LoadModelError {
	#[error("io error: {0}")]
	IO(#[from] std::io::Error),
	#[error("failed to parse gltf: {0}")]
	ParseGltf(#[from] gltf::Error),
}

pub fn load_glb_model<B>(buf_reader: B, device: &Device) -> Result<Mesh, LoadModelError>
where
	B: BufRead,
{
	let vertices = parse_glb_vertices(buf_reader)?;
	let indices: Vec<u32> = (0..vertices.len() as u32).collect();

	Ok(Mesh::with_vertices(&vertices, Some(&indices), device))
}

/// loads an X/Z-centered model and returns its bounds
pub fn load_centered_glb_model<B>(
	buf_reader: B,
	device: &Device,
) -> Result<(Mesh, ModelBounds), LoadModelError>
where
	B: BufRead,
{
	let mut vertices = parse_glb_vertices(buf_reader)?;
	let mut bounds = ModelBounds::from_model(&vertices);
	ModelBounds::center_xz(&mut vertices, &mut bounds);

	let indices: Vec<u32> = (0..vertices.len() as u32).collect();
	let mesh = Mesh::with_vertices(&vertices, Some(&indices), device);

	Ok((mesh, bounds))
}

/// local-space bounds of a model
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ModelBounds {
	pub min: Vector3<f32>,
	pub max: Vector3<f32>,
}
impl ModelBounds {
	pub fn from_model(vertices: &[PCN_Vertex]) -> Self {
		let mut min = Vector3::new(f32::INFINITY, f32::INFINITY, f32::INFINITY);
		let mut max = Vector3::new(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
		for vertex in vertices {
			for (axis, &component) in vertex.position.iter().enumerate() {
				min[axis] = min[axis].min(component);
				max[axis] = max[axis].max(component);
			}
		}
		if vertices.is_empty() {
			min = Vector3::new(0.0, 0.0, 0.0);
			max = Vector3::new(0.0, 0.0, 0.0);
		}
		Self { min, max }
	}

	pub fn size(&self) -> Vector3<f32> {
		self.max - self.min
	}

	pub fn center(&self) -> Vector3<f32> {
		(self.min + self.max) * 0.5
	}

	/// centers X/Z without touching Y
	fn center_xz(vertices: &mut [PCN_Vertex], bounds: &mut ModelBounds) {
		let center = bounds.center();

		for vertex in vertices {
			vertex.position[0] -= center.x;
			vertex.position[2] -= center.z;
		}
		bounds.min.x -= center.x;
		bounds.max.x -= center.x;
		bounds.min.z -= center.z;
		bounds.max.z -= center.z;
	}
}

fn parse_glb_vertices<B: BufRead>(mut buf_reader: B) -> Result<Vec<PCN_Vertex>, LoadModelError> {
	let mut bytes = Vec::new();
	buf_reader.read_to_end(&mut bytes)?;

	let (document, buffers, _images) = gltf::import_slice(&bytes)?;

	let mut vertices: Vec<PCN_Vertex> = Vec::new();

	for mesh in document.meshes() {
		for primitive in mesh.primitives() {
			if primitive.mode() != gltf::mesh::Mode::Triangles {
				continue; // skip lines/points/strips/fans
			}

			let reader = primitive.reader(|buffer| Some(&buffers[buffer.index()]));

			let Some(positions) = reader.read_positions() else {
				continue;
			};
			let positions: Vec<[f32; 3]> = positions.collect();

			let normals: Option<Vec<[f32; 3]>> = reader.read_normals().map(|n| n.collect());

			// primitives may be non-indexed, fall back to sequential indices
			let indices: Vec<u32> = match reader.read_indices() {
				Some(indices) => indices.into_u32().collect(),
				None => (0..positions.len() as u32).collect(),
			};

			for idx in indices {
				let i = idx as usize;
				vertices.push(PCN_Vertex {
					position: positions[i],
					color: [1.0, 1.0, 1.0],
					normal: normals.as_ref().map_or([0.0, 0.0, 0.0], |n| n[i]),
				});
			}
		}
	}

	Ok(vertices)
}
