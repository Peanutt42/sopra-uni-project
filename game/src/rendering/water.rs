use serde::{Deserialize, Serialize};
use sphynx_rendering::{
	BindGroupHandle, DrawCommand, GpuContext, Mesh, MeshHandle, PCN_Vertex, ShaderHandle,
	UniformBufferHandle, sphynx_wesl_include::include_wesl, wesl_builder,
};

const WATER_SHADER_SOURCE: &str = include_wesl!("../assets/shaders", "water");

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Water {
	mesh: MeshHandle,
	shader: ShaderHandle,
	time_uniform: UniformBufferHandle,
	time_bind_group: BindGroupHandle,
	camera_bind_group: BindGroupHandle,
	light_bind_group: BindGroupHandle,
	elapsed: f32,
}
impl Water {
	const SIZE: f32 = 100.0;
	const LEVEL: f32 = -1.0;
	const SUBDIVISIONS: u32 = 32;

	pub fn new(
		gpu_context: &mut GpuContext,
		camera_bind_group: BindGroupHandle,
		light_bind_group: BindGroupHandle,
	) -> Self {
		let step = Self::SIZE / Self::SUBDIVISIONS as f32;
		let half_size = Self::SIZE * 0.5;
		let vertex = |x: f32, z: f32| PCN_Vertex {
			position: [x, Self::LEVEL, z],
			color: [0.04, 0.25, 0.4],
			normal: [0.0, 1.0, 0.0],
		};

		let mut vertices =
			Vec::with_capacity((Self::SUBDIVISIONS * Self::SUBDIVISIONS * 6) as usize);
		for row in 0..Self::SUBDIVISIONS {
			for column in 0..Self::SUBDIVISIONS {
				let x0 = -half_size + column as f32 * step;
				let x1 = x0 + step;
				let z0 = -half_size + row as f32 * step;
				let z1 = z0 + step;

				// two triangles per cell, wound counter-clockwise from above
				vertices.push(vertex(x0, z0));
				vertices.push(vertex(x0, z1));
				vertices.push(vertex(x1, z0));
				vertices.push(vertex(x1, z0));
				vertices.push(vertex(x0, z1));
				vertices.push(vertex(x1, z1));
			}
		}
		let mesh = Mesh::with_vertices(&vertices, None, gpu_context.device());
		let mesh = gpu_context.register_mesh(mesh);

		let (time_uniform, time_bind_group) = gpu_context.register_uniform_pack(
			WATER_SHADER_SOURCE,
			"time",
			Some("Water Time Uniform Buffer"),
		);
		gpu_context.set_uniform_fields(time_uniform, &[("elapsed", 0.0.into())]);

		let shader = gpu_context.create_shader(
			wesl_builder!("../assets/shaders", "water")
				.vertex::<PCN_Vertex>()
				.bind_group("camera", camera_bind_group)
				.bind_group("light", light_bind_group)
				.uniform("time", time_uniform),
		);

		Self {
			mesh,
			shader,
			time_uniform,
			time_bind_group,
			camera_bind_group,
			light_bind_group,
			elapsed: 0.0,
		}
	}

	pub fn update(&mut self, delta_time: f32) {
		self.elapsed += delta_time;
	}

	pub fn upload(&self, gpu_context: &mut GpuContext) {
		gpu_context.set_uniform_fields(self.time_uniform, &[("elapsed", self.elapsed.into())]);
	}

	pub fn draw_command(&self) -> DrawCommand {
		DrawCommand::new(self.shader, self.mesh)
			.with_named_bind_group("camera", self.camera_bind_group)
			.with_named_bind_group("light", self.light_bind_group)
			.with_named_bind_group("time", self.time_bind_group)
	}
}
