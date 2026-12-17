use std::io::Cursor;

use cgmath::{Vector3, vec3};
use rodio::{Decoder, decoder::LoopedDecoder};
use serde::{Deserialize, Serialize};
use sphynx_rendering::{
	BindGroupHandle, Camera, GpuContext, InstanceBuffer, InstanceBufferHandle, MeshHandle,
	Model_InstanceData, ModelBounds, PCN_Vertex, ShaderHandle, Transform, UniformBufferHandle,
	load_centered_glb_model, sphynx_wesl_include::include_wesl, wesl_builder,
};

use crate::{ShipType, rendering::Water};

const DEFAULT_SHADER_SOURCE: &str = include_wesl!("../assets/shaders", "default");

const BACKGROUND_LOOP: &[u8] = include_bytes!("../../assets/audio/background_loop.ogg");

const THUNDER_CLAP_SOUND: &[u8] = include_bytes!("../../assets/audio/thunder_clap.ogg");

const ALARM_SOUND: &[u8] = include_bytes!("../../assets/audio/alarm.ogg");

const EXPLOSION_SOUND: &[u8] = include_bytes!("../../assets/audio/explosion.ogg");

pub const STORM_LIGHT_POSITION: Vector3<f32> = vec3(0.0, 20.0, 0.0);
pub const STORM_LIGHT_COLOR: Vector3<f32> = vec3(0.02, 0.05, 0.09);
pub const FLASH_LIGHT_COLOR: Vector3<f32> = vec3(14.0, 14.0, 14.0);
pub const FLASH_DURATION_SECONDS: f32 = 0.2;

/// all gpu assets created by the game at the start, resources are owned by the engine
#[derive(Debug, Copy, Clone, Serialize, Deserialize)]
pub struct Assets {
	pub default_shader: ShaderHandle,
	pub explorer_ship_mesh: MeshHandle,
	pub explorer_ship_bounds: ModelBounds,
	pub explorer_ship_instances: InstanceBufferHandle,
	pub cruiser_ship_mesh: MeshHandle,
	pub cruiser_ship_bounds: ModelBounds,
	pub cruiser_ship_instances: InstanceBufferHandle,
	pub mothership_mesh: MeshHandle,
	pub mothership_bounds: ModelBounds,
	pub mothership_instances: InstanceBufferHandle,
	pub particle_shader: ShaderHandle,
	pub particle_mesh: MeshHandle,
	pub particle_instances: InstanceBufferHandle,
	pub particle_bounds: ModelBounds,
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
			&[
				("position", STORM_LIGHT_POSITION.into()),
				("color", STORM_LIGHT_COLOR.into()),
			],
		);

		let default_shader = gpu_context.create_shader(
			wesl_builder!("../assets/shaders", "default")
				.vertex::<PCN_Vertex>()
				.instance::<Model_InstanceData>()
				.uniform("camera", camera_uniform)
				.uniform("light", light_uniform),
		);

		let particle_shader = gpu_context.create_shader(
			wesl_builder!("../assets/shaders", "particle")
				.vertex::<PCN_Vertex>()
				.instance::<Model_InstanceData>()
				.uniform("camera", camera_uniform)
				.transparent(),
		);

		let mut load_ship = |bytes: &[u8]| {
			let (ship, ship_bounds) = load_centered_glb_model(bytes, gpu_context.device())
				.expect("failed to load ship model");
			let ship_mesh = gpu_context.register_mesh(ship);
			let ship_instances = gpu_context.register_instance_buffer(InstanceBuffer::new(
				vec![Transform::default().to_model_instance_data()],
				gpu_context.device(),
			));

			(ship_mesh, ship_bounds, ship_instances)
		};

		let (explorer_ship_mesh, explorer_ship_bounds, explorer_ship_instances) = load_ship(
			include_bytes!("../../assets/models/submarine/submarine.glb"),
		);

		let (cruiser_ship_mesh, cruiser_ship_bounds, cruiser_ship_instances) = load_ship(
			include_bytes!("../../assets/models/demo_ship/demo_ship.glb"),
		);

		let (mothership_mesh, mothership_bounds, mothership_instances) = load_ship(include_bytes!(
			"../../assets/models/mothership/mothership.glb"
		));

		let (particle, particle_bounds) = load_centered_glb_model(
			&include_bytes!("../../assets/models/particle/particle.glb")[..],
			gpu_context.device(),
		)
		.expect("failed to load particle model");
		let particle_mesh = gpu_context.register_mesh(particle);
		let particle_instances = gpu_context.register_instance_buffer(InstanceBuffer::new(
			vec![Transform::default().to_model_instance_data()],
			gpu_context.device(),
		));

		let water = Water::new(gpu_context, camera_bind_group, light_bind_group);

		Self {
			default_shader,
			explorer_ship_mesh,
			explorer_ship_bounds,
			explorer_ship_instances,
			cruiser_ship_mesh,
			cruiser_ship_bounds,
			cruiser_ship_instances,
			mothership_mesh,
			mothership_bounds,
			mothership_instances,
			particle_shader,
			particle_mesh,
			particle_instances,
			particle_bounds,
			camera_bind_group,
			camera_uniform,
			light_bind_group,
			light_uniform,
			water,
		}
	}

	pub fn get_background_loop() -> LoopedDecoder<Cursor<&'static [u8]>> {
		Decoder::new_looped(Cursor::new(BACKGROUND_LOOP))
			.expect("failed to load background loop ogg file contents")
	}

	pub fn get_thunder_clap_sound() -> Decoder<Cursor<&'static [u8]>> {
		Decoder::new(Cursor::new(THUNDER_CLAP_SOUND))
			.expect("failed to load thunder clap ogg file contents")
	}

	pub fn get_alarm_sound() -> Decoder<Cursor<&'static [u8]>> {
		Decoder::new(Cursor::new(ALARM_SOUND)).expect("failed to load alarm ogg file contents")
	}

	pub fn get_explosion_sound() -> Decoder<Cursor<&'static [u8]>> {
		Decoder::new(Cursor::new(EXPLOSION_SOUND))
			.expect("failed to load explosion ogg file contents")
	}

	pub fn get_model_bounds_for_ship_type(&self, ship_type: ShipType) -> &ModelBounds {
		match ship_type {
			ShipType::Explorer => &self.explorer_ship_bounds,
			ShipType::Cruiser | ShipType::CustomLength(_) => &self.cruiser_ship_bounds,
			ShipType::Mothership => &self.mothership_bounds,
		}
	}
}
