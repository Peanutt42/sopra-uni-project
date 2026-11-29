use crate::{BindGroupHandle, InstanceBufferHandle, MeshHandle, ShaderHandle};

/// collection of copyable handles to gpu / engine ressources, so that the actual rendering commands
/// to the renderpass can be defered
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct DrawCommand {
	pub(crate) shader: ShaderHandle,
	pub(crate) mesh: MeshHandle,
	pub(crate) instances: Option<InstanceBufferHandle>,
	pub(crate) bind_groups: [Option<BindGroupHandle>; Self::MAX_BIND_GROUPS],
}

impl DrawCommand {
	// TODO: replace this hardcoded index for each bind group slot globally with some shader reflection
	pub const MAX_BIND_GROUPS: usize = 4;

	pub fn new(shader: ShaderHandle, mesh: MeshHandle) -> Self {
		Self {
			shader,
			mesh,
			instances: None,
			bind_groups: [None; Self::MAX_BIND_GROUPS],
		}
	}

	pub fn with_instances(mut self, instances: InstanceBufferHandle) -> Self {
		self.instances = Some(instances);
		self
	}

	pub fn with_bind_group(mut self, index: usize, bind_group: BindGroupHandle) -> Self {
		*self
			.bind_groups
			.get_mut(index)
			.expect("invalid bind group index") = Some(bind_group);
		self
	}

	pub fn with_bind_groups(
		mut self,
		bind_groups: [Option<BindGroupHandle>; Self::MAX_BIND_GROUPS],
	) -> Self {
		self.bind_groups = bind_groups;
		self
	}
}

/// alias for the frame-local list of commands submitted to the renderer
pub type DrawQueue = Vec<DrawCommand>;
