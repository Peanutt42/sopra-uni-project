use std::io::Cursor;

use rodio::{Decoder, decoder::LoopedDecoder};
use serde::{Deserialize, Serialize};
use sphynx_rendering::{
	BindGroupHandle, Camera, GpuContext, InstanceBuffer, InstanceBufferHandle, MeshHandle,
	Model_InstanceData, ModelBounds, PCN_Vertex, ShaderHandle, Transform, UniformBufferHandle,
	load_centered_glb_model, sphynx_wesl_include::include_wesl, wesl_builder,
};

use crate::rendering::Water;

const DEFAULT_SHADER_SOURCE: &str = include_wesl!("../assets/shaders", "default");

const STORM_AT_SEA_BACKGROUND_LOOP: &[u8] =
	include_bytes!("../../assets/audio/storm_at_sea_looping.ogg");

/// all gpu assets created by the game at the start, resources are owned by the engine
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
		let (camera_uniform, camera_bind_group) = gpu_context.register_uniform_pack(
			DEFAULT_SHADER_SOURCE,
			"camera",
			Some("CameraUniformBuffer"),
		);
		let camera = Camera::default();
		gpu_context.set_uniform_fields(
			camera_uniform,
			&[
				("proj_view", camera.get_projection_view_matrix(1.0).into()),
				("position", camera.position.into()),
			],
		);

		let (light_uniform, light_bind_group) = gpu_context.register_uniform_pack(
			DEFAULT_SHADER_SOURCE,
			"light",
			Some("LightUniformBuffer"),
		);
		gpu_context.set_uniform_fields(
			light_uniform,
			&[("position", [0.0; 3].into()), ("color", [0.0; 3].into())],
		);

		let default_shader = gpu_context.create_shader(
			wesl_builder!("../assets/shaders", "default")
				.vertex::<PCN_Vertex>()
				.instance::<Model_InstanceData>()
				.uniform("camera", camera_uniform)
				.uniform("light", light_uniform),
		);

		let (ship, ship_bounds) = load_centered_glb_model(
			include_bytes!("../../assets/models/demo_ship/demo_ship.glb") as &[u8],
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

	pub fn get_storm_at_sea_background_loop() -> LoopedDecoder<Cursor<&'static [u8]>> {
		Decoder::new_looped(Cursor::new(STORM_AT_SEA_BACKGROUND_LOOP))
			.expect("failed to load storm at sea background loop ogg file contents")
	}
}
