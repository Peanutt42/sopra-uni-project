use cgmath::{Euler, Quaternion, Rad, Vector3};
use sphynx_hecs_component::hecs_component;
use sphynx_rendering::{Model_InstanceData, Transform};

pub mod fire;
pub mod fog;

const RISE_END: f32 = 0.18;
const DECAY_START: f32 = 0.75;

#[hecs_component(default = "particle_default")]
pub struct Particle {
	pub age: f32,
	pub lifetime: f32,
	pub position: Vector3<f32>,
	pub velocity: Vector3<f32>,
	pub rotation: Vector3<f32>,
	pub spin: Vector3<f32>,
	pub size: f32,
}

fn particle_default() -> Particle {
	Particle {
		age: 0.0,
		lifetime: 1.0,
		position: Vector3::new(0.0, 0.0, 0.0),
		velocity: Vector3::new(0.0, 0.0, 0.0),
		rotation: Vector3::new(0.0, 0.0, 0.0),
		spin: Vector3::new(0.0, 0.0, 0.0),
		size: 1.0,
	}
}

impl Particle {
	pub fn progress(&self) -> f32 {
		(self.age / self.lifetime).clamp(0.0, 1.0)
	}

	pub fn advance(&mut self, dt: f32) {
		self.age += dt;
		self.position += self.velocity * dt;
		self.rotation = wrap_angles(self.rotation + self.spin * dt);
	}
}

/// normalized lifetime amount in 0.0..=1.0
pub fn amount(progress: f32) -> f32 {
	let p = progress.clamp(0.0, 1.0);
	if p < RISE_END {
		smoothstep(p / RISE_END)
	} else if p < DECAY_START {
		1.0 - 0.5 * smoothstep((p - RISE_END) / (DECAY_START - RISE_END))
	} else {
		0.5 * (1.0 - smoothstep((p - DECAY_START) / (1.0 - DECAY_START)))
	}
}

pub fn build_instance(
	particle: &Particle,
	model_diameter: f32,
	max_size: f32,
	extra_scale: f32,
	color: [f32; 4],
) -> Model_InstanceData {
	let model_diameter = model_diameter.max(f32::EPSILON);
	let progress = particle.progress();
	let scale = max_size * particle.size * amount(progress) * extra_scale / model_diameter;
	let rotation = Quaternion::from(Euler::new(
		Rad(particle.rotation.x),
		Rad(particle.rotation.y),
		Rad(particle.rotation.z),
	));
	let transform = Transform::new(
		particle.position,
		rotation,
		Vector3::new(scale, scale, scale),
	);
	transform.to_model_instance_data().with_color(color)
}

fn smoothstep(t: f32) -> f32 {
	let t = t.clamp(0.0, 1.0);
	t * t * (3.0 - 2.0 * t)
}

pub fn mix(a: Vector3<f32>, b: Vector3<f32>, t: f32) -> Vector3<f32> {
	a + (b - a) * t
}

pub fn wrap_angles(angles: Vector3<f32>) -> Vector3<f32> {
	angles.map(|angle| angle.rem_euclid(std::f32::consts::TAU))
}
