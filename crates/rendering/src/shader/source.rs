use crate::shader::{ShaderReflection, ShaderReflectionError};
use std::borrow::Cow;

/// WGSL source together with the reflection data gathered from it
///
/// this lets pipeline creation validate the already-reflected source instead of parsing it again
#[derive(Debug, Clone)]
pub(crate) struct ReflectedShaderSource<'a> {
	wgsl: Cow<'a, str>,
	reflection: ShaderReflection,
}

impl<'a> ReflectedShaderSource<'a> {
	/// parses and reflects WGSL source once
	pub(crate) fn from_wgsl(wgsl: impl Into<Cow<'a, str>>) -> Result<Self, ShaderReflectionError> {
		let wgsl = wgsl.into();
		let reflection = ShaderReflection::from_wgsl(&wgsl)?;
		Ok(Self { wgsl, reflection })
	}

	pub(crate) fn wgsl(&self) -> &str {
		&self.wgsl
	}

	pub(crate) fn reflection(&self) -> &ShaderReflection {
		&self.reflection
	}

	pub(crate) fn into_reflection(self) -> ShaderReflection {
		self.reflection
	}
}
