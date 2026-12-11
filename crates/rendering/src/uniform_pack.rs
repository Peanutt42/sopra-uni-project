use crate::shader::{
	ReflectedUniform, ReflectedUniformField, ShaderReflectionError, UniformFieldType,
};
use cgmath::{Matrix4, Point3, Vector3};
use thiserror::Error;

/// typed value that can be written into a reflected uniform field
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UniformValue {
	/// this is a [f32; 1] instead of a simple f32 so that bytemuck can simply give a &[u8] simply from a &[f32]
	F32([f32; 1]),
	Vec2([f32; 2]),
	Vec3([f32; 3]),
	Vec4([f32; 4]),
	Mat4([[f32; 4]; 4]),
}

impl UniformValue {
	fn field_type(&self) -> UniformFieldType {
		match self {
			Self::F32(_) => UniformFieldType::F32,
			Self::Vec2(_) => UniformFieldType::Vec2,
			Self::Vec3(_) => UniformFieldType::Vec3,
			Self::Vec4(_) => UniformFieldType::Vec4,
			Self::Mat4(_) => UniformFieldType::Mat4x4,
		}
	}

	fn bytes(&self) -> &[u8] {
		match self {
			Self::F32(value) => bytemuck::cast_slice(value),
			Self::Vec2(value) => bytemuck::cast_slice(value),
			Self::Vec3(value) => bytemuck::cast_slice(value),
			Self::Vec4(value) => bytemuck::cast_slice(value),
			Self::Mat4(value) => bytemuck::cast_slice(value),
		}
	}
}

impl From<f32> for UniformValue {
	fn from(value: f32) -> Self {
		Self::F32([value])
	}
}

impl From<[f32; 2]> for UniformValue {
	fn from(value: [f32; 2]) -> Self {
		Self::Vec2(value)
	}
}

impl From<[f32; 3]> for UniformValue {
	fn from(value: [f32; 3]) -> Self {
		Self::Vec3(value)
	}
}

impl From<[f32; 4]> for UniformValue {
	fn from(value: [f32; 4]) -> Self {
		Self::Vec4(value)
	}
}

impl From<[[f32; 4]; 4]> for UniformValue {
	fn from(value: [[f32; 4]; 4]) -> Self {
		Self::Mat4(value)
	}
}

impl From<Point3<f32>> for UniformValue {
	fn from(value: Point3<f32>) -> Self {
		Self::Vec3(value.into())
	}
}

impl From<Vector3<f32>> for UniformValue {
	fn from(value: Vector3<f32>) -> Self {
		Self::Vec3(value.into())
	}
}

impl From<Matrix4<f32>> for UniformValue {
	fn from(value: Matrix4<f32>) -> Self {
		Self::Mat4(value.into())
	}
}

/// errors that can happen while packing named uniform fields
#[derive(Debug, Error)]
pub enum UniformPackError {
	#[error(transparent)]
	Reflection(#[from] ShaderReflectionError),
	#[error("shader has no uniform named `{name}`")]
	MissingUniform { name: String },
	#[error("uniform `{name}` uses @binding({binding}), but only binding 0 is supported")]
	UnsupportedBinding { name: String, binding: u32 },
	#[error("uniform buffer was not created from reflected uniform fields")]
	NotPacked,
	#[error("uniform `{uniform}` has no field named `{field}`")]
	UnknownField { uniform: String, field: String },
	#[error("field `{uniform}.{field}` expects {expected:?}, but got {actual:?}")]
	TypeMismatch {
		uniform: String,
		field: String,
		expected: UniformFieldType,
		actual: UniformFieldType,
	},
	#[error(
		"field `{uniform}.{field}` has invalid byte range {start}..{end} for a {size}-byte uniform"
	)]
	InvalidFieldRange {
		uniform: String,
		field: String,
		start: usize,
		end: usize,
		size: usize,
	},
}

/// cpu-side mirror of a reflected uniform buffer
#[derive(Debug, Clone)]
pub(crate) struct UniformPackData {
	uniform: String,
	fields: Vec<ReflectedUniformField>,
	data: Vec<u8>,
	dirty: bool,
}

impl UniformPackData {
	pub(crate) fn new(uniform: &ReflectedUniform) -> Self {
		Self {
			uniform: uniform.name.clone(),
			fields: uniform.fields.clone(),
			data: vec![0; uniform.size as usize],
			dirty: false,
		}
	}

	pub(crate) fn data(&self) -> &[u8] {
		&self.data
	}

	pub(crate) fn is_dirty(&self) -> bool {
		self.dirty
	}

	pub(crate) fn reset_dirty(&mut self) {
		self.dirty = false;
	}

	/// validates and writes all fields before touching the cpu-side buffer
	pub(crate) fn set_fields(
		&mut self,
		fields: &[(&str, UniformValue)],
	) -> Result<(), UniformPackError> {
		let mut writes = Vec::with_capacity(fields.len());

		for (field_name, value) in fields {
			let field = self
				.fields
				.iter()
				.find(|field| field.name == *field_name)
				.ok_or_else(|| UniformPackError::UnknownField {
					uniform: self.uniform.clone(),
					field: (*field_name).to_string(),
				})?;

			let expected = value.field_type();
			if field.ty != expected {
				return Err(UniformPackError::TypeMismatch {
					uniform: self.uniform.clone(),
					field: (*field_name).to_string(),
					expected: field.ty.clone(),
					actual: expected,
				});
			}

			let start = field.offset as usize;
			let end = start + field.size as usize;
			if end > self.data.len() {
				return Err(UniformPackError::InvalidFieldRange {
					uniform: self.uniform.clone(),
					field: (*field_name).to_string(),
					start,
					end,
					size: self.data.len(),
				});
			}

			writes.push((start, value.bytes()));
		}

		for (start, bytes) in writes {
			let data_slice = &mut self.data[start..start + bytes.len()];

			if !self.dirty && data_slice != bytes {
				self.dirty = true;
			}

			data_slice.copy_from_slice(bytes);
		}

		Ok(())
	}
}
