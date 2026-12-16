// engine knows this, no need for many duplicate # Safety docs
#![allow(clippy::missing_safety_doc)]

use crate::{Config, Game, Screen, SerializedGame, screens::HelpPage};
use sphynx_audio::AudioManager;
use sphynx_input::Input;
use sphynx_logging::error;
use sphynx_rendering::{GpuContext, Renderer};
use web_time::Instant;

/// creates external game structure
#[cfg_attr(feature = "hot-reload", unsafe(no_mangle))]
pub fn sphynx_engine_game_create(gpu_context: &mut GpuContext) -> *mut Game {
	Box::into_raw(Box::new(crate::game_create(gpu_context)))
}

/// deletes external game structure
#[cfg_attr(feature = "hot-reload", unsafe(no_mangle))]
pub unsafe fn sphynx_engine_game_destroy(game: *mut Game) {
	if !game.is_null() {
		drop(unsafe { Box::from_raw(game) });
	}
}

#[cfg_attr(feature = "hot-reload", unsafe(no_mangle))]
pub unsafe fn sphynx_engine_game_update(
	game: *mut Game,
	input: &Input,
	audio: Option<&AudioManager>,
	dt: f32,
	frame: u64,
) -> bool {
	assert!(!game.is_null());

	let game = unsafe { &mut *game };

	crate::game_update(game, input, audio, dt, frame)
}

#[cfg_attr(feature = "hot-reload", unsafe(no_mangle))]
pub unsafe fn sphynx_engine_game_render(game: *const Game, renderer: &mut Renderer) {
	if game.is_null() {
		return;
	}

	let game = unsafe { &*game };

	crate::game_render(game, renderer);
}

#[cfg_attr(feature = "hot-reload", unsafe(no_mangle))]
pub unsafe fn sphynx_engine_game_egui_render(
	game: *mut Game,
	ctx: &egui::Context,
	audio: Option<&AudioManager>,
) {
	if game.is_null() {
		return;
	}

	let game = unsafe { &mut *game };

	crate::game_egui_render(game, ctx, audio);
}

#[cfg_attr(feature = "hot-reload", unsafe(no_mangle))]
pub unsafe fn sphynx_engine_game_debug_egui_render(game: *mut Game, ui: &mut egui::Ui) {
	#[cfg(any(feature = "debug", debug_assertions))]
	{
		if game.is_null() {
			return;
		}

		let game = unsafe { &mut *game };

		crate::game_debug_egui_render(game, ui);
	}
	#[cfg(not(any(feature = "debug", debug_assertions)))]
	{
		let _ = game;
		let _ = ui;
	}
}

/// gets run before hot-reloading
#[cfg_attr(feature = "hot-reload", unsafe(no_mangle))]
pub unsafe fn sphynx_engine_game_serialize(game: *const Game) -> SerializedGame {
	if game.is_null() {
		panic!("game is null");
	}
	let game = unsafe { &*game };

	let serialized_screen = match serde_json::to_value(&game.screen) {
		Ok(serialized_screen) => serialized_screen,
		Err(err) => {
			panic!("[GAME] failed to serialize screen state before reload: {err}");
		}
	};

	let serialized_help_page = match serde_json::to_value(game.help_page) {
		Ok(serialized_help_page) => serialized_help_page,
		Err(err) => {
			panic!("[GAME] failed to serialize help page state before reload: {err}");
		}
	};

	match sphynx_hecs_component::serialization::serialize_snapshot::<String>(&game.world) {
		Ok(world_snapshot) => SerializedGame {
			world_snapshot,
			serialized_screen,
			serialized_help_page,
			assets: game.assets,
			background_loop_started: game.background_loop_start.is_some(),
			#[cfg(any(debug_assertions, feature = "debug"))]
			particles_paused: game.particles_paused,
			fog: game.fog.clone(),
		},
		Err(err) => {
			panic!("[GAME] failed to serialize world before reload: {err}");
		}
	}
}

/// gets run after hot-reloading, restoring the state before the hot-reload
#[cfg_attr(feature = "hot-reload", unsafe(no_mangle))]
pub fn sphynx_engine_game_deserialize(
	serialized_game: SerializedGame,
	_gpu_context: &mut GpuContext,
) -> *mut Game {
	let screen = match serde_json::from_value(serialized_game.serialized_screen) {
		Ok(screen) => screen,
		Err(e) => {
			error!(
				Game,
				"failed to deserialize game state from before hot reloading, \
					creating default StartScreen from scratch: {e}"
			);
			let config = Config::load();
			Screen::create_default(config)
		}
	};
	let help_page = match serde_json::from_value(serialized_game.serialized_help_page) {
		Ok(help_page) => help_page,
		Err(e) => {
			error!(
				Game,
				"failed to deserialize help page state from before hot reloading, closing help page: {e}"
			);
			HelpPage::default()
		}
	};

	let world = match sphynx_hecs_component::serialization::deserialize_snapshot(
		serialized_game.world_snapshot,
	) {
		Ok(world) => world,
		Err(e) => {
			error!(
				Game,
				"failed to deserialize game snapshot from before hot reloading, \
					starting with an empty world: {e}"
			);
			hecs::World::new()
		}
	};

	let game = Game {
		world,
		screen,
		help_page,
		// the mesh lives in the engine registry, so the handle survives the
		// game library being unloaded and reloaded
		assets: serialized_game.assets,
		background_loop_start: if serialized_game.background_loop_started {
			Some(Instant::now())
		} else {
			None
		},
		#[cfg(any(debug_assertions, feature = "debug"))]
		particles_paused: serialized_game.particles_paused,
		fog: serialized_game.fog,
	};

	Box::into_raw(Box::new(game))
}

/// simply for verifying if the hot-reload was successful
#[cfg_attr(feature = "hot-reload", unsafe(no_mangle))]
pub fn sphynx_engine_game_version() -> u64 {
	crate::VERSION
}

/// only used for the egui entity inspector debug window
#[cfg_attr(feature = "hot-reload", unsafe(no_mangle))]
pub unsafe fn sphynx_engine_game_get_hecs_world(game: *mut Game) -> *mut hecs::World {
	if game.is_null() {
		panic!("game is null");
	}
	let game = unsafe { &mut *game };
	&mut game.world
}

/// only used for the egui entity inspector debug window
#[cfg_attr(feature = "hot-reload", unsafe(no_mangle))]
pub fn sphynx_engine_game_get_component_types() -> Vec<&'static sphynx_hecs_component::ComponentType>
{
	sphynx_hecs_component::registered_component_types()
		.into_iter()
		.collect()
}
