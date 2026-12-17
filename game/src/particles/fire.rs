use crate::particles::{Particle, amount, build_instance, mix};
use cgmath::Vector3;
use rand::RngExt;
use sphynx_hecs_component::hecs_component;
use sphynx_rendering::Model_InstanceData;

const IMPACT_PARTICLES: usize = 30;
const IMPACT_EMIT_RATE: f32 = 10.0;
const STABLE_EMIT_RATE: f32 = 6.0;
const CALMDOWN_SECONDS: f32 = 2.0;
const LIFETIME_SECONDS: f32 = 1.2;

const FIRE_ALPHA: f32 = 1.0;
const MAX_SMOKE_ALPHA: f32 = 0.4;
const SMOKE_ALPHA_START: f32 = 0.5;
const SMOKE_ALPHA_END: f32 = 0.7;
const MAX_PARTICLE_SIZE: f32 = 0.45;

const FIRE_ORANGE: Vector3<f32> = Vector3::new(1.0, 0.55, 0.1);
const FIRE_RED: Vector3<f32> = Vector3::new(0.9, 0.1, 0.05);
const DARK_RED: Vector3<f32> = Vector3::new(0.35, 0.03, 0.03);
const SMOKE_GRAY: Vector3<f32> = Vector3::new(0.28, 0.28, 0.28);

enum SpawnKind {
	Impact,
	Steady,
}

impl SpawnKind {
	fn color_progress(self) -> f32 {
		match self {
			Self::Impact => 0.0,
			Self::Steady => 0.2,
		}
	}
}

/// fire/smoke visuals in combination with `Particle`
#[hecs_component(default = "fire_default")]
pub struct Fire {
	pub color: Vector3<f32>,
	pub color_progress: f32,
}

fn fire_default() -> Fire {
	Fire {
		color: FIRE_ORANGE,
		color_progress: 0.0,
	}
}

/// one entity per hit cell, continuously emitting particles that calm down over time
#[hecs_component(default = "hit_cell_emitter_default")]
pub struct HitCellEmitter {
	pub age: f32,
	pub accumulator: f32,
	pub position: Vector3<f32>,
}

fn hit_cell_emitter_default() -> HitCellEmitter {
	HitCellEmitter {
		age: 0.0,
		accumulator: 0.0,
		position: Vector3::new(0.0, 0.0, 0.0),
	}
}

/// spawns the dense impact burst and leaves an emitter behind at the hit cell
pub fn spawn_hit(world: &mut hecs::World, center: Vector3<f32>) {
	let mut rng = rand::rng();
	for _ in 0..IMPACT_PARTICLES {
		spawn_particle(world, center, SpawnKind::Impact, &mut rng);
	}
	world.spawn((HitCellEmitter {
		age: 0.0,
		accumulator: 0.0,
		position: center,
	},));
}

/// particle system: emit from hit cells, integrate motion and despawn expired particles
pub fn update(world: &mut hecs::World, dt: f32) {
	let mut emissions = Vec::new();
	for emitter in world.query_mut::<&mut HitCellEmitter>() {
		emitter.age += dt;
		// cap accumulator to prevent indefinitely growing workload
		emitter.accumulator = (emitter.accumulator + emission_rate(emitter.age) * dt).min(4.0);
		while emitter.accumulator >= 1.0 {
			emitter.accumulator -= 1.0;
			emissions.push(emitter.position);
		}
	}

	let mut rng = rand::rng();
	for position in emissions {
		spawn_particle(world, position, SpawnKind::Steady, &mut rng);
	}

	let mut expired = Vec::new();
	for (entity, (particle, fire)) in
		world.query_mut::<(hecs::Entity, (&mut Particle, &mut Fire))>()
	{
		particle.advance(dt);
		particle.velocity.y -= 0.2 * dt;
		let color_progress = (particle.progress() + fire.color_progress).clamp(0.0, 1.0);
		fire.color = color_at(color_progress);
		if particle.progress() >= 1.0 {
			expired.push(entity);
		}
	}

	for entity in expired {
		let _ = world.despawn(entity);
	}
}

/// builds instanced model data from the current ECS particles
pub fn instances(world: &hecs::World, model_diameter: f32) -> Vec<Model_InstanceData> {
	let mut query = world.query::<(&Particle, &Fire)>();
	query
		.iter()
		.map(|(particle, fire)| {
			let progress = particle.progress();
			let color_progress = (progress + fire.color_progress).clamp(0.0, 1.0);
			build_instance(
				particle,
				model_diameter,
				MAX_PARTICLE_SIZE,
				1.0,
				[
					fire.color.x,
					fire.color.y,
					fire.color.z,
					alpha_at(color_progress, amount(progress)),
				],
			)
		})
		.collect()
}

fn spawn_particle(
	world: &mut hecs::World,
	center: Vector3<f32>,
	kind: SpawnKind,
	rng: &mut impl RngExt,
) {
	let tau = std::f32::consts::TAU;
	let color_progress = kind.color_progress();
	world.spawn((
		Particle {
			age: 0.0,
			lifetime: LIFETIME_SECONDS * rng.random_range(0.8..1.2),
			position: Vector3::new(
				center.x + rng.random_range(-0.25..0.25),
				center.y + 0.1,
				center.z + rng.random_range(-0.25..0.25),
			),
			velocity: Vector3::new(
				rng.random_range(-1.0..1.0),
				rng.random_range(0.8..2.0),
				rng.random_range(-1.0..1.0),
			),
			rotation: Vector3::new(
				rng.random_range(0.0..tau),
				rng.random_range(0.0..tau),
				rng.random_range(0.0..tau),
			),
			spin: Vector3::new(
				rng.random_range(-1.5..1.5),
				rng.random_range(-1.5..1.5),
				rng.random_range(-1.5..1.5),
			),
			size: rng.random_range(0.65..1.0),
		},
		Fire {
			color: color_at(color_progress),
			color_progress,
		},
	));
}

fn emission_rate(age: f32) -> f32 {
	// exponentially fades to the steady rate
	let t = (age / CALMDOWN_SECONDS).clamp(0.0, 1.0);
	STABLE_EMIT_RATE + (IMPACT_EMIT_RATE - STABLE_EMIT_RATE) * (-4.0 * t).exp()
}

/// fire is opaque, once smoke max alpha is MAX_SMOKE_ALPHA
fn alpha_at(color_progress: f32, amount: f32) -> f32 {
	let smoke = ((color_progress - SMOKE_ALPHA_START) / (SMOKE_ALPHA_END - SMOKE_ALPHA_START))
		.clamp(0.0, 1.0);
	let max_alpha = FIRE_ALPHA + (MAX_SMOKE_ALPHA - FIRE_ALPHA) * smoke;
	max_alpha * amount
}

fn color_at(progress: f32) -> Vector3<f32> {
	if progress < 0.25 {
		mix(FIRE_ORANGE, FIRE_RED, progress / 0.25)
	} else if progress < 0.5 {
		mix(FIRE_RED, DARK_RED, (progress - 0.25) / 0.25)
	} else {
		mix(DARK_RED, SMOKE_GRAY, (progress - 0.5) / 0.5)
	}
}
