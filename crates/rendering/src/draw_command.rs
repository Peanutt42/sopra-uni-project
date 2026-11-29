use crate::{BindGroupHandle, GpuContext, InstanceBufferHandle, MeshHandle, ShaderHandle};
use sphynx_logging::error;
use std::collections::HashMap;

/// collection of copyable handles to gpu / engine ressources, so that the actual rendering commands
/// to the renderpass can be defered
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrawCommand {
	pub(crate) shader: ShaderHandle,
	pub(crate) mesh: MeshHandle,
	pub(crate) instances: Option<InstanceBufferHandle>,
	named_bind_groups: Vec<(&'static str, BindGroupHandle)>,
}

impl DrawCommand {
	pub fn new(shader: ShaderHandle, mesh: MeshHandle) -> Self {
		Self {
			shader,
			mesh,
			instances: None,
			named_bind_groups: Vec::new(),
		}
	}

	pub fn with_instances(mut self, instances: InstanceBufferHandle) -> Self {
		self.instances = Some(instances);
		self
	}

	/// binds a resource by the WGSL name of its uniform global. the `@group` index is
	/// resolved from shader reflection when the command is issued
	pub fn with_named_bind_group(
		mut self,
		name: &'static str,
		bind_group: BindGroupHandle,
	) -> Self {
		self.named_bind_groups.push((name, bind_group));
		self
	}

	/// resolves named bind groups into the numeric slots expected by `wgpu`
	pub(crate) fn resolve_named_bind_groups(
		&self,
		gpu_context: &GpuContext,
	) -> HashMap<usize, BindGroupHandle> {
		if self.named_bind_groups.is_empty() {
			return HashMap::new();
		}

		let shader = gpu_context.shader(self.shader);
		let reflection = shader.reflection();
		let mut resolved = HashMap::<usize, BindGroupHandle>::new();
		for (name, bind_group) in self.named_bind_groups.iter() {
			let group_index = match reflection.uniform_group(name) {
				Some(group_index) => group_index,
				None => {
					error!(
						Rendering,
						"shader `{}` has no uniform named `{name}`, ignoring",
						shader_label(shader)
					);
					continue;
				}
			} as usize;

			let prev_slot = resolved.insert(group_index, *bind_group);
			if prev_slot.is_some() {
				error!(
					Rendering,
					"shader `{}` has multiple bind groups bound to uniform group {group_index}",
					shader_label(shader)
				);
			}
		}

		resolved
	}
}

fn shader_label(shader: &crate::Shader) -> &str {
	shader.label().unwrap_or("unnamed")
}

/// alias for the frame-local list of commands submitted to the renderer
pub type DrawQueue = Vec<DrawCommand>;
