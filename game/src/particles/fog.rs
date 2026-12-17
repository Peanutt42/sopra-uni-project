use crate::{
	Position,
	board_layout::{BoardLayout, BoardSide},
	particles::{Particle, build_instance},
};
use cgmath::Vector3;
use rand::RngExt;
use sphynx_hecs_component::hecs_component;
use sphynx_rendering::Model_InstanceData;
use std::collections::HashMap;

const FOG_PER_CELL: usize = 2;
const FOG_EMIT_RATE: f32 = 0.8;
const FOG_LIFETIME_SECONDS: f32 = 4.0;
const FADE_SECONDS: f32 = 0.8;
const WIND: Vector3<f32> = Vector3::new(0.8, 0.05, 0.2);
const FOG_COLOR: Vector3<f32> = Vector3::new(1.0, 1.0, 1.0);
const FOG_MAX_ALPHA: f32 = 0.25;
const FOG_SIZE_SCALE: f32 = 1.375;
const FOG_START_AGE_JITTER_SECONDS: f32 = 2.0;
const FOG_SPIN_MAX: f32 = 0.4;

#[derive(Debug, Clone, Default)]
struct CellFog {
	age: f32,
	accumulator: f32,
}

/// fog emission state so particles can be spawned directly from board state
#[derive(Debug, Clone, Default)]
pub struct FogState {
	cells: HashMap<(BoardSide, i32, i32), CellFog>,
}

/// fog-specific visuals/behavior in combination with `Particle`
#[hecs_component]
pub struct Fog {
	pub fade: f32,
	pub side: BoardSide,
}

/// fog system: emits from hidden cells, drifts by wind and fades over revealed cells
pub fn update(
	world: &mut hecs::World,
	dt: f32,
	layout: &BoardLayout,
	is_hidden: impl Fn(BoardSide, Position) -> bool,
	state: &mut FogState,
) {
	let mut rng = rand::rng();
	let board_size = layout.board_size();

	// spawn fog directly from current board state (hidden cells)
	for side in [BoardSide::Player, BoardSide::Enemy] {
		for x in 0..board_size.x {
			for y in 0..board_size.y {
				let cell = Position::new(x as i32, y as i32);
				if !is_hidden(side, cell) {
					state.cells.remove(&(side, x as i32, y as i32));
					continue;
				}

				let center = layout.cell_center(side, cell);
				let key = (side, x as i32, y as i32);
				let cell_fog = state.cells.entry(key).or_insert_with(|| {
					// initial fog for newly hidden cell
					for _ in 0..FOG_PER_CELL {
						spawn_particle(world, center, side, &mut rng);
					}
					CellFog {
						age: rng.random_range(0.0..FOG_START_AGE_JITTER_SECONDS),
						accumulator: rng.random_range(0.0..1.0),
					}
				});

				cell_fog.age += dt;
				cell_fog.accumulator = (cell_fog.accumulator + FOG_EMIT_RATE * dt).min(4.0);
				while cell_fog.accumulator >= 1.0 {
					cell_fog.accumulator -= 1.0;
					spawn_particle(world, center, side, &mut rng);
				}
			}
		}
	}

	let mut expired = Vec::new();
	for (entity, (particle, fog)) in world.query_mut::<(hecs::Entity, (&mut Particle, &mut Fog))>()
	{
		particle.advance(dt);

		if layout
			.cell_at(particle.position, fog.side)
			.is_none_or(|cell| !is_hidden(fog.side, cell))
		{
			fog.fade -= dt / FADE_SECONDS;
			if fog.fade <= 0.0 {
				expired.push(entity);
			}
		}
		if particle.progress() >= 1.0 {
			expired.push(entity);
		}
	}

	for entity in expired {
		let _ = world.despawn(entity);
	}
}

/// Model_InstanceData for fog particles
pub fn instances(world: &hecs::World, model_diameter: f32) -> Vec<Model_InstanceData> {
	let mut query = world.query::<(&Particle, &Fog)>();
	query
		.iter()
		.map(|(particle, fog)| {
			let progress = particle.progress();
			let alpha = (crate::particles::amount(progress) * fog.fade).clamp(0.0, 1.0);
			build_instance(
				particle,
				model_diameter,
				FOG_SIZE_SCALE,
				fog.fade,
				[FOG_COLOR.x, FOG_COLOR.y, FOG_COLOR.z, FOG_MAX_ALPHA * alpha],
			)
		})
		.collect()
}

fn spawn_particle(
	world: &mut hecs::World,
	center: Vector3<f32>,
	side: BoardSide,
	rng: &mut impl RngExt,
) {
	let velocity = Vector3::new(
		WIND.x + rng.random_range(-0.2..0.2),
		WIND.y + rng.random_range(-0.05..0.05),
		WIND.z + rng.random_range(-0.2..0.2),
	);
	world.spawn((
		Particle {
			age: 0.0,
			lifetime: FOG_LIFETIME_SECONDS * rng.random_range(0.8..1.2),
			position: Vector3::new(
				center.x + rng.random_range(-0.4..0.4),
				center.y + 0.1,
				center.z + rng.random_range(-0.4..0.4),
			),
			velocity,
			rotation: Vector3::new(
				rng.random_range(0.0..std::f32::consts::TAU),
				rng.random_range(0.0..std::f32::consts::TAU),
				rng.random_range(0.0..std::f32::consts::TAU),
			),
			spin: Vector3::new(
				rng.random_range(-FOG_SPIN_MAX..FOG_SPIN_MAX),
				rng.random_range(-FOG_SPIN_MAX..FOG_SPIN_MAX),
				rng.random_range(-FOG_SPIN_MAX..FOG_SPIN_MAX),
			),
			size: rng.random_range(0.6..1.0),
		},
		Fog { fade: 1.0, side },
	));
}
