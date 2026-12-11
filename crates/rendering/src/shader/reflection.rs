use super::{VERTEX_ENTRY_POINT, VertexLayoutInfo};
use thiserror::Error;
use wgpu::{ShaderStages, VertexAttribute, VertexBufferLayout, VertexFormat, VertexStepMode};

/// errors that can happen while reflecting WGSL shader source
#[derive(Debug, Error)]
pub enum ShaderReflectionError {
	#[error("shader source is not WGSL")]
	NotWgsl,
	#[error("failed to parse WGSL shader:\n{0}")]
	Parse(String),
	#[error("failed to validate WGSL shader: {0}")]
	Validate(String),
	#[error("shader is missing the `{name}` vertex entry point")]
	MissingVertexEntryPoint { name: &'static str },
	#[error("unsupported vertex input `{name}`: {ty}")]
	UnsupportedVertexInput { name: String, ty: String },
	#[error("uniform `{name}` is missing a @group/@binding")]
	MissingUniformBinding { name: String },
	#[error("shader has no uniform named `{name}`")]
	UnknownUniform { name: String },
	#[error("could not determine the byte size of uniform `{name}`")]
	UniformSize { name: String },
	#[error(transparent)]
	Validation(#[from] ShaderValidationError),
}

/// errors that can happen when checking reflected layouts against cpu-side layouts
#[derive(Debug, Error)]
pub enum ShaderValidationError {
	#[error("shader expects {expected} vertex buffer layout(s), but {actual} were provided")]
	VertexBufferCountMismatch { expected: usize, actual: usize },
	#[error("vertex buffer `{name}` expects {expected} attribute(s), found {actual}")]
	VertexAttributeCountMismatch {
		name: String,
		expected: usize,
		actual: usize,
	},
	#[error("vertex buffer `{name}` @location({location}) expects {expected:?}, found {actual:?}")]
	VertexAttributeFormatMismatch {
		name: String,
		location: u32,
		expected: VertexFormat,
		actual: VertexFormat,
	},
	#[error(
		"vertex buffer `{name}` @location({location}) is `{expected:?}` in the shader, but `{actual}` in the Rust layout"
	)]
	VertexAttributeNameMismatch {
		name: String,
		location: u32,
		expected: Option<String>,
		actual: String,
	},
	#[error(
		"vertex buffer `{name}` @location({location}) has byte offset {actual} in Rust, but the shader layout uses {expected}"
	)]
	VertexAttributeOffsetMismatch {
		name: String,
		location: u32,
		expected: u64,
		actual: u64,
	},
	#[error(
		"vertex buffer `{name}` has array_stride {actual}, but its attributes need at least {required}"
	)]
	VertexBufferStrideTooSmall {
		name: String,
		actual: u64,
		required: u64,
	},
	#[error("uniform `{name}` uses @binding({binding}), but only binding 0 is supported")]
	UnsupportedUniformBinding { name: String, binding: u32 },
	#[error(
		"uniform `{name}` needs a bind group layout for @group({group}), but none was provided"
	)]
	MissingBindGroupLayout { name: String, group: u32 },
	#[error("reloaded shader is missing uniform `{name}` expected by the existing uniform buffer")]
	MissingUniform { name: String },
	#[error(
		"uniform `{name}` layout changed across hot reload (group/binding/size/visibility/fields no longer match the existing uniform buffer)"
	)]
	UniformLayoutChanged { name: String },
}

/// layout information extracted from a shaders WGSL source
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShaderReflection {
	/// vertex inputs of the `vs_main` entry point, in argument order
	pub vertex_inputs: Vec<ReflectedVertexInput>,
	/// uniform globals found in the shader, sorted by group and binding
	pub uniforms: Vec<ReflectedUniform>,
}

/// one vertex shader argument. struct arguments are flattened into their location members
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReflectedVertexInput {
	pub name: Option<String>,
	pub attributes: Vec<ReflectedVertexAttribute>,
}

/// a single `@location` vertex attribute. matrix inputs are expanded into one attribute per column
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReflectedVertexAttribute {
	pub name: Option<String>,
	pub location: u32,
	pub format: VertexFormat,
	pub offset: u64,
}

/// a cpu-side vertex layout after its shader locations have been resolved from reflection
///
/// derive macros generate attributes with locations local to the buffer (0, 1, 2, ...), while
/// WGSL declarations may start at any location. this keeps the final locations shaders choose
/// out of the Rust structs: a shader can move its inputs without changing the cpu layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedVertexLayout {
	pub array_stride: u64,
	pub step_mode: VertexStepMode,
	pub attributes: Vec<VertexAttribute>,
}

impl ResolvedVertexLayout {
	/// borrows the resolved layout for pipeline creation
	pub fn as_wgpu(&self) -> VertexBufferLayout<'_> {
		VertexBufferLayout {
			array_stride: self.array_stride,
			step_mode: self.step_mode,
			attributes: &self.attributes,
		}
	}
}

/// resolved layouts for the vertex buffer and optional instance buffer
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedVertexLayouts {
	pub vertex: ResolvedVertexLayout,
	pub instance: Option<ResolvedVertexLayout>,
}

/// `var<uniform>` global and its reflected layout
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReflectedUniform {
	pub name: String,
	pub group: u32,
	pub binding: u32,
	pub size: u64,
	pub fields: Vec<ReflectedUniformField>,
	pub visibility: ShaderStages,
}

/// field of a reflected uniform struct
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReflectedUniformField {
	pub name: String,
	pub offset: u64,
	pub size: u64,
	pub ty: UniformFieldType,
}

/// subset of WGSL field types that can be written by the named uniform packer
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UniformFieldType {
	F32,
	Vec2,
	Vec3,
	Vec4,
	Mat4x4,
	Other(String),
}

impl ShaderReflection {
	/// parses, validates and reflects WGSL source
	pub fn from_wgsl(source: &str) -> Result<Self, ShaderReflectionError> {
		let module = naga::front::wgsl::parse_str(source)
			.map_err(|error| ShaderReflectionError::Parse(error.emit_to_string(source)))?;

		naga::valid::Validator::new(
			naga::valid::ValidationFlags::all(),
			naga::valid::Capabilities::all(),
		)
		.validate(&module)
		.map_err(|error| {
			let shader_error = naga::error::ShaderError {
				source: source.to_string(),
				label: None,
				inner: Box::new(error),
			};
			ShaderReflectionError::Validate(shader_error.to_string())
		})?;

		let global_ctx = naga::proc::GlobalCtx {
			types: &module.types,
			constants: &module.constants,
			overrides: &module.overrides,
			global_expressions: &module.global_expressions,
		};
		let stage_usage = reflect_stage_usage(&module);

		Ok(Self {
			vertex_inputs: reflect_vertex_inputs(&module)?,
			uniforms: reflect_uniforms(&module, global_ctx, &stage_usage)?,
		})
	}

	/// looks up a reflected uniform by its WGSL global name
	pub fn uniform(&self, name: &str) -> Option<&ReflectedUniform> {
		self.uniforms.iter().find(|uniform| uniform.name == name)
	}

	/// returns the `@group` slot used by a reflected uniform
	pub fn uniform_group(&self, name: &str) -> Option<u32> {
		self.uniform(name).map(|uniform| uniform.group)
	}

	/// checks that the supplied vertex buffer layouts match the reflected `vs_main` inputs
	///
	/// attributes are compared in field order. their cpu-side `shader_location` is ignored
	/// because the shader may place its inputs at any locations
	pub fn validate_vertex_layouts(
		&self,
		vertex_layout: &VertexLayoutInfo,
		instance_layout: Option<&VertexLayoutInfo>,
	) -> Result<(), ShaderValidationError> {
		self.resolve_vertex_layouts(vertex_layout, instance_layout)
			.map(|_| ())
	}

	/// validates the supplied layouts and resolves their attributes' `shader_location`s from the
	/// reflected shader inputs
	///
	/// this is what lets Rust structs stay location-independent: generated layouts use local
	/// locations starting at zero, while this method maps them onto whatever locations the WGSL
	/// entry point declares for each buffer
	pub fn resolve_vertex_layouts(
		&self,
		vertex_layout: &VertexLayoutInfo,
		instance_layout: Option<&VertexLayoutInfo>,
	) -> Result<ResolvedVertexLayouts, ShaderValidationError> {
		let layouts = std::iter::once(vertex_layout)
			.chain(instance_layout)
			.collect::<Vec<_>>();

		if self.vertex_inputs.len() != layouts.len() {
			return Err(ShaderValidationError::VertexBufferCountMismatch {
				expected: self.vertex_inputs.len(),
				actual: layouts.len(),
			});
		}

		let mut resolved = self
			.vertex_inputs
			.iter()
			.zip(layouts)
			.enumerate()
			.map(|(index, (input, layout))| resolve_vertex_layout(index, input, layout))
			.collect::<Result<Vec<_>, _>>()?
			.into_iter();

		Ok(ResolvedVertexLayouts {
			vertex: resolved.next().expect("vertex input count was checked"),
			instance: resolved.next(),
		})
	}

	/// checks that every reflected uniform has a supplied bind group layout
	///
	/// the type of the supplied layout is intentionally generic so this can also be used before
	/// any gpu resources exist
	pub fn validate_bind_groups<T>(
		&self,
		supplied_layouts: &[Option<T>],
	) -> Result<(), ShaderValidationError> {
		for uniform in &self.uniforms {
			// uniform resources are currently created one per bind group at binding 0
			if uniform.binding != 0 {
				return Err(ShaderValidationError::UnsupportedUniformBinding {
					name: uniform.name.clone(),
					binding: uniform.binding,
				});
			}

			let has_layout = supplied_layouts
				.get(uniform.group as usize)
				.is_some_and(Option::is_some);
			if !has_layout {
				return Err(ShaderValidationError::MissingBindGroupLayout {
					name: uniform.name.clone(),
					group: uniform.group,
				});
			}
		}

		Ok(())
	}

	/// checks that a reloaded shader still matches the uniform layouts expected by existing cpu-side
	/// uniform packs/buffers
	pub fn validate_uniform_layout_compatibility(
		&self,
		previous: &Self,
	) -> Result<(), ShaderValidationError> {
		for old_uniform in &previous.uniforms {
			let Some(new_uniform) = self.uniform(&old_uniform.name) else {
				return Err(ShaderValidationError::MissingUniform {
					name: old_uniform.name.clone(),
				});
			};

			if old_uniform != new_uniform {
				return Err(ShaderValidationError::UniformLayoutChanged {
					name: old_uniform.name.clone(),
				});
			}
		}

		Ok(())
	}
}

/// validates one cpu layout against a reflected shader input and copies over the shader locations
fn resolve_vertex_layout(
	index: usize,
	input: &ReflectedVertexInput,
	layout: &VertexLayoutInfo,
) -> Result<ResolvedVertexLayout, ShaderValidationError> {
	let name = input
		.name
		.clone()
		.unwrap_or_else(|| format!("vertex buffer {index}"));
	let wgpu_layout = &layout.layout;

	if input.attributes.len() != wgpu_layout.attributes.len()
		|| input.attributes.len() != layout.attribute_names.len()
	{
		return Err(ShaderValidationError::VertexAttributeCountMismatch {
			name,
			expected: input.attributes.len(),
			actual: wgpu_layout.attributes.len(),
		});
	}

	let mut attributes = Vec::with_capacity(wgpu_layout.attributes.len());
	for ((expected, actual), rust_name) in input
		.attributes
		.iter()
		.zip(wgpu_layout.attributes)
		.zip(layout.attribute_names)
	{
		let location = expected.location;
		if expected.name.as_deref() != Some(*rust_name) {
			return Err(ShaderValidationError::VertexAttributeNameMismatch {
				name,
				location,
				expected: expected.name.clone(),
				actual: (*rust_name).to_string(),
			});
		}
		if actual.format != expected.format {
			return Err(ShaderValidationError::VertexAttributeFormatMismatch {
				name,
				location,
				expected: expected.format,
				actual: actual.format,
			});
		}
		if actual.offset != expected.offset {
			return Err(ShaderValidationError::VertexAttributeOffsetMismatch {
				name,
				location,
				expected: expected.offset,
				actual: actual.offset,
			});
		}
		attributes.push(VertexAttribute {
			format: actual.format,
			offset: actual.offset,
			shader_location: location,
		});
	}

	let required_stride = input
		.attributes
		.iter()
		.map(|attribute| attribute.offset + attribute.format.size())
		.max()
		.unwrap_or(0);
	if wgpu_layout.array_stride < required_stride {
		return Err(ShaderValidationError::VertexBufferStrideTooSmall {
			name,
			actual: wgpu_layout.array_stride,
			required: required_stride,
		});
	}

	Ok(ResolvedVertexLayout {
		array_stride: wgpu_layout.array_stride,
		step_mode: wgpu_layout.step_mode,
		attributes,
	})
}

fn reflect_stage_usage(module: &naga::Module) -> Vec<ShaderStages> {
	let mut usage = vec![ShaderStages::empty(); module.global_variables.len()];

	for entry_point in &module.entry_points {
		let stage = stage_mask(entry_point.stage);
		for (_, expression) in entry_point.function.expressions.iter() {
			if let naga::Expression::GlobalVariable(handle) = expression {
				usage[handle.index()] |= stage;
			}
		}
	}

	usage
}

fn reflect_vertex_inputs(
	module: &naga::Module,
) -> Result<Vec<ReflectedVertexInput>, ShaderReflectionError> {
	let entry_point = module
		.entry_points
		.iter()
		.find(|entry_point| {
			entry_point.stage == naga::ShaderStage::Vertex && entry_point.name == VERTEX_ENTRY_POINT
		})
		.ok_or(ShaderReflectionError::MissingVertexEntryPoint {
			name: VERTEX_ENTRY_POINT,
		})?;

	let mut inputs = Vec::new();
	for argument in &entry_point.function.arguments {
		if let Some(input) = reflect_vertex_argument(module, argument)? {
			inputs.push(input);
		}
	}

	Ok(inputs)
}

fn reflect_vertex_argument(
	module: &naga::Module,
	argument: &naga::FunctionArgument,
) -> Result<Option<ReflectedVertexInput>, ShaderReflectionError> {
	let name = argument.name.clone();
	let display_name = name.clone().unwrap_or_else(|| "argument".to_string());

	match &argument.binding {
		Some(naga::Binding::Location { location, .. }) => {
			let mut attributes = Vec::new();
			push_type_attributes(
				module,
				argument.ty,
				*location,
				0,
				&display_name,
				&mut attributes,
			)?;
			Ok(Some(ReflectedVertexInput { name, attributes }))
		}
		Some(naga::Binding::BuiltIn(_)) => Ok(None),
		None => {
			let naga::TypeInner::Struct { members, .. } = &module.types[argument.ty].inner else {
				return Err(unsupported_vertex_input(
					&display_name,
					&module.types[argument.ty].inner,
				));
			};

			let mut attributes = Vec::new();
			let mut offset = 0;
			for member in members {
				let member_name = member
					.name
					.clone()
					.unwrap_or_else(|| format!("field_{}", attributes.len()));
				match &member.binding {
					Some(naga::Binding::Location { location, .. }) => {
						offset = push_type_attributes(
							module,
							member.ty,
							*location,
							offset,
							&member_name,
							&mut attributes,
						)?;
					}
					Some(naga::Binding::BuiltIn(_)) => {}
					None => {
						return Err(unsupported_vertex_input(
							&member_name,
							&module.types[member.ty].inner,
						));
					}
				}
			}

			if attributes.is_empty() {
				Ok(None)
			} else {
				Ok(Some(ReflectedVertexInput { name, attributes }))
			}
		}
	}
}

fn push_type_attributes(
	module: &naga::Module,
	ty: naga::Handle<naga::Type>,
	location: u32,
	offset: u64,
	name: &str,
	attributes: &mut Vec<ReflectedVertexAttribute>,
) -> Result<u64, ShaderReflectionError> {
	match &module.types[ty].inner {
		naga::TypeInner::Scalar(scalar) | naga::TypeInner::Atomic(scalar) => {
			let format = vertex_format(scalar.kind, scalar.width, 1).ok_or_else(|| {
				ShaderReflectionError::UnsupportedVertexInput {
					name: name.to_string(),
					ty: format!("{scalar:?}"),
				}
			})?;
			attributes.push(ReflectedVertexAttribute {
				name: Some(name.to_string()),
				location,
				format,
				offset,
			});
			Ok(offset + format.size())
		}
		naga::TypeInner::Vector { size, scalar } => {
			let format =
				vertex_format(scalar.kind, scalar.width, *size as u8).ok_or_else(|| {
					ShaderReflectionError::UnsupportedVertexInput {
						name: name.to_string(),
						ty: format!("{scalar:?} x {size:?}"),
					}
				})?;
			attributes.push(ReflectedVertexAttribute {
				name: Some(name.to_string()),
				location,
				format,
				offset,
			});
			Ok(offset + format.size())
		}
		naga::TypeInner::Matrix {
			columns,
			rows,
			scalar,
		} => {
			let format =
				vertex_format(scalar.kind, scalar.width, *rows as u8).ok_or_else(|| {
					ShaderReflectionError::UnsupportedVertexInput {
						name: name.to_string(),
						ty: format!("{scalar:?} x {rows:?} columns"),
					}
				})?;
			let column_count = u32::from(*columns as u8);
			for column in 0..column_count {
				attributes.push(ReflectedVertexAttribute {
					name: Some(format!("{name}[{column}]")),
					location: location + column,
					format,
					offset: offset + u64::from(column) * format.size(),
				});
			}
			Ok(offset + u64::from(column_count) * format.size())
		}
		inner => Err(unsupported_vertex_input(name, inner)),
	}
}

fn vertex_format(kind: naga::ScalarKind, width: u8, components: u8) -> Option<VertexFormat> {
	use VertexFormat as Format;
	use naga::ScalarKind as Kind;

	match (kind, width, components) {
		(Kind::Float, 2, 1) => Some(Format::Float16),
		(Kind::Float, 2, 2) => Some(Format::Float16x2),
		(Kind::Float, 2, 4) => Some(Format::Float16x4),
		(Kind::Float, 4, 1) => Some(Format::Float32),
		(Kind::Float, 4, 2) => Some(Format::Float32x2),
		(Kind::Float, 4, 3) => Some(Format::Float32x3),
		(Kind::Float, 4, 4) => Some(Format::Float32x4),
		(Kind::Float, 8, 1) => Some(Format::Float64),
		(Kind::Float, 8, 2) => Some(Format::Float64x2),
		(Kind::Float, 8, 3) => Some(Format::Float64x3),
		(Kind::Float, 8, 4) => Some(Format::Float64x4),
		(Kind::Uint, 1, 1) => Some(Format::Uint8),
		(Kind::Uint, 1, 2) => Some(Format::Uint8x2),
		(Kind::Uint, 1, 4) => Some(Format::Uint8x4),
		(Kind::Uint, 2, 1) => Some(Format::Uint16),
		(Kind::Uint, 2, 2) => Some(Format::Uint16x2),
		(Kind::Uint, 2, 4) => Some(Format::Uint16x4),
		(Kind::Uint, 4, 1) => Some(Format::Uint32),
		(Kind::Uint, 4, 2) => Some(Format::Uint32x2),
		(Kind::Uint, 4, 3) => Some(Format::Uint32x3),
		(Kind::Uint, 4, 4) => Some(Format::Uint32x4),
		(Kind::Sint, 1, 1) => Some(Format::Sint8),
		(Kind::Sint, 1, 2) => Some(Format::Sint8x2),
		(Kind::Sint, 1, 4) => Some(Format::Sint8x4),
		(Kind::Sint, 2, 1) => Some(Format::Sint16),
		(Kind::Sint, 2, 2) => Some(Format::Sint16x2),
		(Kind::Sint, 2, 4) => Some(Format::Sint16x4),
		(Kind::Sint, 4, 1) => Some(Format::Sint32),
		(Kind::Sint, 4, 2) => Some(Format::Sint32x2),
		(Kind::Sint, 4, 3) => Some(Format::Sint32x3),
		(Kind::Sint, 4, 4) => Some(Format::Sint32x4),
		_ => None,
	}
}

fn reflect_uniforms(
	module: &naga::Module,
	global_ctx: naga::proc::GlobalCtx<'_>,
	stage_usage: &[ShaderStages],
) -> Result<Vec<ReflectedUniform>, ShaderReflectionError> {
	let mut uniforms = Vec::new();

	for (handle, global) in module.global_variables.iter() {
		if global.space != naga::AddressSpace::Uniform {
			continue;
		}

		let name = global
			.name
			.clone()
			.unwrap_or_else(|| format!("uniform_{}", handle.index()));
		let binding = global
			.binding
			.as_ref()
			.ok_or_else(|| ShaderReflectionError::MissingUniformBinding { name: name.clone() })?;

		let ty = &module.types[global.ty];
		let size = ty
			.inner
			.try_size(global_ctx)
			.ok_or_else(|| ShaderReflectionError::UniformSize { name: name.clone() })?
			as u64;

		let fields = match &ty.inner {
			naga::TypeInner::Struct { members, .. } => members
				.iter()
				.enumerate()
				.map(|(index, member)| {
					let field_name = member
						.name
						.clone()
						.unwrap_or_else(|| format!("field_{index}"));
					let field_size = module.types[member.ty]
						.inner
						.try_size(global_ctx)
						.ok_or_else(|| ShaderReflectionError::UniformSize {
							name: format!("{name}.{field_name}"),
						})? as u64;
					Ok(ReflectedUniformField {
						name: field_name,
						offset: u64::from(member.offset),
						size: field_size,
						ty: reflect_uniform_field_type(module, member.ty),
					})
				})
				.collect::<Result<Vec<_>, ShaderReflectionError>>()?,
			_ => Vec::new(),
		};

		let visibility = {
			let used_stages = stage_usage[handle.index()];
			if used_stages.is_empty() {
				ShaderStages::VERTEX_FRAGMENT
			} else {
				used_stages
			}
		};

		uniforms.push(ReflectedUniform {
			name,
			group: binding.group,
			binding: binding.binding,
			size,
			fields,
			visibility,
		});
	}

	uniforms.sort_by_key(|uniform| (uniform.group, uniform.binding));
	Ok(uniforms)
}

fn reflect_uniform_field_type(
	module: &naga::Module,
	ty: naga::Handle<naga::Type>,
) -> UniformFieldType {
	let is_f32 =
		|scalar: &naga::Scalar| scalar.kind == naga::ScalarKind::Float && scalar.width == 4;

	match &module.types[ty].inner {
		naga::TypeInner::Scalar(scalar) if is_f32(scalar) => UniformFieldType::F32,
		naga::TypeInner::Vector { size, scalar } if is_f32(scalar) => match *size as u8 {
			2 => UniformFieldType::Vec2,
			3 => UniformFieldType::Vec3,
			4 => UniformFieldType::Vec4,
			_ => UniformFieldType::Other(format!("vec{size:?}<f32>")),
		},
		naga::TypeInner::Matrix {
			columns,
			rows,
			scalar,
		} if is_f32(scalar) && *columns as u8 == 4 && *rows as u8 == 4 => UniformFieldType::Mat4x4,
		inner => UniformFieldType::Other(format!("{inner:?}")),
	}
}

fn stage_mask(stage: naga::ShaderStage) -> ShaderStages {
	match stage {
		naga::ShaderStage::Vertex => ShaderStages::VERTEX,
		naga::ShaderStage::Fragment => ShaderStages::FRAGMENT,
		naga::ShaderStage::Compute => ShaderStages::COMPUTE,
		_ => todo!("add further convertions here"),
	}
}

fn unsupported_vertex_input(name: &str, inner: &naga::TypeInner) -> ShaderReflectionError {
	ShaderReflectionError::UnsupportedVertexInput {
		name: name.to_string(),
		ty: format!("{inner:?}"),
	}
}
