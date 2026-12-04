use cgmath::{Angle, Deg, InnerSpace, Matrix4, Point3, Rad, Vector3, perspective};
use serde::{Deserialize, Serialize};
use wgpu::SurfaceConfiguration;

/// represents the game's camera view
/// TODO: add roll
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Camera {
	pub position: Point3<f32>,
	pub yaw: Rad<f32>,
	pub pitch: Rad<f32>,
	pub fov: f32,
	pub z_near: f32,
	pub z_far: f32,
}

impl Camera {
	const WORLD_UP: Vector3<f32> = Vector3 {
		x: 0.0,
		y: 1.0,
		z: 0.0,
	};

	pub fn new(
		position: Point3<f32>,
		yaw: Rad<f32>,
		pitch: Rad<f32>,
		fov: f32,
		z_near: f32,
		z_far: f32,
	) -> Self {
		Self {
			position,
			yaw,
			pitch,
			fov,
			z_near,
			z_far,
		}
	}

	/// cgmath's projections use the OpenGL -1..1 depth range, WebGPU expects 0..1.
	/// Multiplied into clip space after the projection, this maps near -> 0 and
	/// far -> 1 for both perspective and orthographic cameras.
	const OPENGL_TO_WEBGPU_DEPTH: Matrix4<f32> = Matrix4::new(
		1.0, 0.0, 0.0, 0.0, //
		0.0, 1.0, 0.0, 0.0, //
		0.0, 0.0, 0.5, 0.0, //
		0.0, 0.0, 0.5, 1.0, //
	);

	/// combines projection and view matrix (look-at-matrix)
	pub fn get_projection_view_matrix(&self, aspect: f32) -> Matrix4<f32> {
		let proj = perspective(Deg(self.fov), aspect, self.z_near, self.z_far);

		let view = Matrix4::look_to_rh(
			self.position,
			self.get_forward_direction(),
			self.get_up_direction(),
		);

		Self::OPENGL_TO_WEBGPU_DEPTH * proj * view
	}

	/// aspect ratio with safe fallback to 16/9 on invalid width/height (for ex. when window is
	/// minimized)
	pub fn get_aspect(width: f32, height: f32) -> f32 {
		let aspect = width / height;
		if aspect.is_finite() && aspect > 0.0 {
			aspect
		} else {
			16.0 / 9.0
		}
	}

	pub fn get_aspect_from_swapchain(swapchain_config: &SurfaceConfiguration) -> f32 {
		Self::get_aspect(
			swapchain_config.width as f32,
			swapchain_config.height as f32,
		)
	}

	pub fn get_forward_direction(&self) -> Vector3<f32> {
		let (yaw_sin, yaw_cos) = self.yaw.sin_cos();
		let (pitch_sin, pitch_cos) = self.pitch.sin_cos();

		Vector3::new(yaw_cos * pitch_cos, pitch_sin, yaw_sin * pitch_cos).normalize()
	}

	pub fn get_right_direction(&self) -> Vector3<f32> {
		let forward = self.get_forward_direction();

		// looking straight down/up makes the cross product with WORLD_UP degenerate
		if forward.y.abs() > 0.999 {
			return Vector3::new(1.0, 0.0, 0.0);
		}

		forward.cross(Self::WORLD_UP).normalize()
	}

	pub fn get_up_direction(&self) -> Vector3<f32> {
		self.get_right_direction()
			.cross(self.get_forward_direction())
			.normalize()
	}
}

impl Default for Camera {
	fn default() -> Self {
		Self::new(
			Point3::<f32>::new(0.0, 0.0, 0.0),
			Deg(-90.0).into(),
			Rad(0.0),
			90.0,
			0.1,
			1000.0,
		)
	}
}
