use crate::{
	Mesh, Shader, instance_buffer::InstanceBuffer, instance_data::Model_InstanceData,
	uniform_buffer::UniformBufferResource,
};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::{
	fmt,
	hash::{Hash, Hasher},
	marker::PhantomData,
};
use wgpu::{BindGroup, BindGroupLayout};

/// stable, copyable reference to an engine-owned gpu resource
///
/// handles remain valid across game hot-reloads as the resources lifetime is bound to the
/// renderer's registry, not in the game crate
pub struct Handle<T> {
	index: u32,
	generation: u32,
	_marker: PhantomData<fn() -> T>,
}

// manually implemented as deriving them would add `T: Copy + Clone + ...`
// bounds even though cloning the handles does not affect the underlying T at all
impl<T> Copy for Handle<T> {}
impl<T> Clone for Handle<T> {
	fn clone(&self) -> Self {
		*self
	}
}
impl<T> PartialEq for Handle<T> {
	fn eq(&self, other: &Self) -> bool {
		self.index == other.index && self.generation == other.generation
	}
}
impl<T> Eq for Handle<T> {}
impl<T> Hash for Handle<T> {
	fn hash<H: Hasher>(&self, state: &mut H) {
		self.index.hash(state);
		self.generation.hash(state);
	}
}

// serialized game state carries handles across hot reloads, same problem as with Copy/Clone
impl<T> Serialize for Handle<T> {
	fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
		(self.index, self.generation).serialize(serializer)
	}
}
impl<'de, T> Deserialize<'de> for Handle<T> {
	fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
		let (index, generation) = <(u32, u32)>::deserialize(deserializer)?;
		Ok(Self::new(index as usize, generation))
	}
}

impl<T> Handle<T> {
	pub(crate) fn new(index: usize, generation: u32) -> Self {
		Self {
			index: index as u32,
			generation,
			_marker: PhantomData,
		}
	}
}
impl<T> fmt::Debug for Handle<T> {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("Handle")
			.field("index", &self.index)
			.field("generation", &self.generation)
			.finish_non_exhaustive()
	}
}

/// container that holds the gpu ressource, referenced by a [`Handle`]
struct Slot<T> {
	generation: u32,
	value: Option<T>,
}

struct ResourceTable<T> {
	slots: Vec<Slot<T>>,
	free: Vec<u32>,
}

impl<T> Default for ResourceTable<T> {
	fn default() -> Self {
		Self {
			slots: Vec::new(),
			free: Vec::new(),
		}
	}
}

impl<T> ResourceTable<T> {
	fn insert(&mut self, value: T) -> Handle<T> {
		if let Some(index) = self.free.pop() {
			let slot = &mut self.slots[index as usize];
			debug_assert!(slot.value.is_none());
			slot.generation = slot.generation.wrapping_add(1).max(1);
			slot.value = Some(value);
			Handle::new(index as usize, slot.generation)
		} else {
			let index = self.slots.len();
			let generation = 1; // start off with 1 so that gen 0 is invalid / uninitialized
			self.slots.push(Slot {
				generation,
				value: Some(value),
			});
			Handle::new(index, generation)
		}
	}

	fn get(&self, handle: Handle<T>) -> Option<&T> {
		let slot = self.slots.get(handle.index as usize)?;
		(slot.generation == handle.generation)
			.then_some(slot.value.as_ref())
			.flatten()
	}

	fn get_mut(&mut self, handle: Handle<T>) -> Option<&mut T> {
		let slot = self.slots.get_mut(handle.index as usize)?;
		(slot.generation == handle.generation)
			.then_some(slot.value.as_mut())
			.flatten()
	}

	fn remove(&mut self, handle: Handle<T>) -> Option<T> {
		let slot = self.slots.get_mut(handle.index as usize)?;
		if slot.generation != handle.generation {
			return None;
		}

		let value = slot.value.take()?;
		self.free.push(handle.index);
		Some(value)
	}
}

/// a bind group owned by the engine, stored in the resource registry
pub struct BindGroupResource {
	pub bind_group: BindGroup,
	pub layout: BindGroupLayout,
}

/// collection of gpu resources owned by the engine and addressable by stable handles
#[derive(Default)]
pub struct ResourceRegistry {
	shaders: ResourceTable<Shader>,
	meshes: ResourceTable<Mesh>,
	bind_groups: ResourceTable<BindGroupResource>,
	instance_buffers: ResourceTable<InstanceBuffer<Model_InstanceData>>,
	uniform_buffers: ResourceTable<UniformBufferResource>,
}
impl ResourceRegistry {
	pub fn insert_shader(&mut self, shader: Shader) -> Handle<Shader> {
		self.shaders.insert(shader)
	}

	pub fn shader(&self, handle: Handle<Shader>) -> Option<&Shader> {
		self.shaders.get(handle)
	}

	pub fn shader_mut(&mut self, handle: Handle<Shader>) -> Option<&mut Shader> {
		self.shaders.get_mut(handle)
	}

	pub fn remove_shader(&mut self, handle: Handle<Shader>) -> Option<Shader> {
		self.shaders.remove(handle)
	}

	pub fn insert_mesh(&mut self, mesh: Mesh) -> Handle<Mesh> {
		self.meshes.insert(mesh)
	}

	pub fn mesh(&self, handle: Handle<Mesh>) -> Option<&Mesh> {
		self.meshes.get(handle)
	}

	pub fn mesh_mut(&mut self, handle: Handle<Mesh>) -> Option<&mut Mesh> {
		self.meshes.get_mut(handle)
	}

	pub fn remove_mesh(&mut self, handle: Handle<Mesh>) -> Option<Mesh> {
		self.meshes.remove(handle)
	}

	pub fn insert_bind_group(
		&mut self,
		bind_group: BindGroup,
		layout: BindGroupLayout,
	) -> Handle<BindGroupResource> {
		self.bind_groups
			.insert(BindGroupResource { bind_group, layout })
	}

	pub fn bind_group(&self, handle: Handle<BindGroupResource>) -> Option<&BindGroupResource> {
		self.bind_groups.get(handle)
	}

	pub fn bind_group_mut(
		&mut self,
		handle: Handle<BindGroupResource>,
	) -> Option<&mut BindGroupResource> {
		self.bind_groups.get_mut(handle)
	}

	pub fn remove_bind_group(
		&mut self,
		handle: Handle<BindGroupResource>,
	) -> Option<BindGroupResource> {
		self.bind_groups.remove(handle)
	}

	pub fn insert_instance_buffer(
		&mut self,
		buffer: InstanceBuffer<Model_InstanceData>,
	) -> Handle<InstanceBuffer<Model_InstanceData>> {
		self.instance_buffers.insert(buffer)
	}

	pub fn instance_buffer(
		&self,
		handle: Handle<InstanceBuffer<Model_InstanceData>>,
	) -> Option<&InstanceBuffer<Model_InstanceData>> {
		self.instance_buffers.get(handle)
	}

	pub fn instance_buffer_mut(
		&mut self,
		handle: Handle<InstanceBuffer<Model_InstanceData>>,
	) -> Option<&mut InstanceBuffer<Model_InstanceData>> {
		self.instance_buffers.get_mut(handle)
	}

	pub fn remove_instance_buffer(
		&mut self,
		handle: Handle<InstanceBuffer<Model_InstanceData>>,
	) -> Option<InstanceBuffer<Model_InstanceData>> {
		self.instance_buffers.remove(handle)
	}

	pub fn insert_uniform_buffer(
		&mut self,
		buffer: UniformBufferResource,
	) -> Handle<UniformBufferResource> {
		self.uniform_buffers.insert(buffer)
	}

	pub fn uniform_buffer(
		&self,
		handle: Handle<UniformBufferResource>,
	) -> Option<&UniformBufferResource> {
		self.uniform_buffers.get(handle)
	}

	pub fn uniform_buffer_mut(
		&mut self,
		handle: Handle<UniformBufferResource>,
	) -> Option<&mut UniformBufferResource> {
		self.uniform_buffers.get_mut(handle)
	}

	pub fn uniform_buffers(&self) -> impl Iterator<Item = &UniformBufferResource> {
		self.uniform_buffers
			.slots
			.iter()
			.filter_map(|slot| slot.value.as_ref())
	}
}
