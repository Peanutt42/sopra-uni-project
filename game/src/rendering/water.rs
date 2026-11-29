use serde::{Deserialize, Serialize};
use sphynx_rendering::{
	BindGroupHandle, DrawCommand, GpuContext, Mesh, MeshHandle, PCN_Vertex, ShaderHandle,
	ShaderStages, UniformBufferHandle, include_shader,
};

#[repr(C)]
#[derive(Debug, Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
struct TimeUniform {
	elapsed: f32,
	_padding: [f32; 3],
}

impl TimeUniform {
	fn new(elapsed: f32) -> Self {
		Self {
			elapsed,
			_padding: [0.0; 3],
		}
	}
}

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

				// Two triangles per cell, wound counter-clockwise from above.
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

		let (time_uniform, time_layout, time_bind_group) = gpu_context.register_uniform_buffer(
			bytemuck::bytes_of(&TimeUniform::new(0.0)),
			ShaderStages::VERTEX,
			Some("Water Time Uniform Buffer"),
		);

		let camera_layout = gpu_context.bind_group(camera_bind_group).layout.clone();
		let light_layout = gpu_context.bind_group(light_bind_group).layout.clone();

		let shader = include_shader!(
			"../assets/shaders",
			"water",
			&[
				Some(&camera_layout),
				Some(&light_layout),
				Some(&time_layout)
			],
			gpu_context.device(),
			gpu_context.target_format()
		);
		let shader = gpu_context.register_shader(shader);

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
		gpu_context.set_uniform_data(
			self.time_uniform,
			bytemuck::bytes_of(&TimeUniform::new(self.elapsed)),
		);
	}

	pub fn draw_command(&self) -> DrawCommand {
		DrawCommand::new(self.shader, self.mesh).with_bind_groups([
			Some(self.camera_bind_group),
			Some(self.light_bind_group),
			Some(self.time_bind_group),
			None,
		])
	}
}
