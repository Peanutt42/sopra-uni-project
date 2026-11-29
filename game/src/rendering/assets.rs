use serde::{Deserialize, Serialize};
use sphynx_rendering::{
	BindGroupHandle, Camera, GpuContext, InstanceBuffer, InstanceBufferHandle, MeshHandle,
	ModelBounds, ShaderHandle, ShaderStages, Transform, UniformBufferHandle,
	include_instanced_shader, load_centered_obj_model,
};

use crate::rendering::{CameraUniform, LightUniform, Water};

/// all gpu assets created by the game at the start, ressources are owned by the engine
#[derive(Debug, Copy, Clone, Serialize, Deserialize)]
pub struct Assets {
	pub default_shader: ShaderHandle,
	pub ship_mesh: MeshHandle,
	pub ship_bounds: ModelBounds,
	pub ship_instances: InstanceBufferHandle,
	pub camera_uniform: UniformBufferHandle,
	pub camera_bind_group: BindGroupHandle,
	pub light_uniform: UniformBufferHandle,
	pub light_bind_group: BindGroupHandle,
	pub water: Water,
}

impl Assets {
	pub fn new(gpu_context: &mut GpuContext) -> Self {
		let (camera_uniform, camera_layout, camera_bind_group) = gpu_context
			.register_uniform_buffer(
				bytemuck::bytes_of(&CameraUniform::from_camera(&Camera::default(), 1.0)),
				ShaderStages::VERTEX_FRAGMENT,
				Some("CameraUniformBuffer"),
			);

		let (light_uniform, light_layout, light_bind_group) = gpu_context.register_uniform_buffer(
			bytemuck::bytes_of(&LightUniform::new([0.0; 3], [0.0; 3])),
			ShaderStages::FRAGMENT,
			Some("LightUniformBuffer"),
		);

		let default_shader = include_instanced_shader!(
			"../assets/shaders",
			"default",
			&[Some(&camera_layout), Some(&light_layout)],
			gpu_context.device(),
			gpu_context.target_format()
		);
		let default_shader = gpu_context.register_shader(default_shader);

		let (ship, ship_bounds) = load_centered_obj_model(
			include_bytes!("../../../assets/models/demo_ship/demo_ship.obj") as &[u8],
			gpu_context.device(),
		)
		.expect("failed to load ship model");
		let ship_mesh = gpu_context.register_mesh(ship);
		let ship_instances = gpu_context.register_instance_buffer(InstanceBuffer::new(
			vec![Transform::default().to_model_instance_data()],
			gpu_context.device(),
		));

		let water = Water::new(gpu_context, camera_bind_group, light_bind_group);

		Self {
			default_shader,
			ship_mesh,
			ship_bounds,
			ship_instances,
			camera_bind_group,
			camera_uniform,
			light_bind_group,
			light_uniform,
			water,
		}
	}
}
