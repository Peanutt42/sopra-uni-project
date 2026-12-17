#![allow(clippy::not_unsafe_ptr_arg_deref)]

use sphynx_audio::AudioManager;
use sphynx_input::Input;
use sphynx_rendering::{Camera, GpuContext, Renderer};
use web_time::{Duration, Instant};

pub mod hot_reload_api;

mod screens;
pub use screens::Screen;

pub mod ui;

pub mod rendering;

mod assets;
pub use assets::Assets;

mod validation;
pub use validation::{
	PlacementViolation, does_there_exists_any_possible_valid_placement, validate_ship_placement,
};

mod board_layout;

mod camera_controller;
pub use camera_controller::CameraController;

mod config;
pub use config::{
	BoardSize, Config, ConfigValidationError, LightningEventConfig, LoadConfigError, ShipConfig,
	WSServerConfig,
};

mod particles;

mod game_save;
use game_save::{
	GameSaveFormat, GameSaveName, collect_game_saves, delete_game_save, read_game_save,
	write_game_save,
};

mod platform;

mod ship;
pub use ship::{Orientation, Position, Ship, ShipType};

mod board_state;
pub use board_state::{
	AttackError, AttackOutcome, BoardState, CellState, EnemyBoardView, EnemyCellView,
};

mod ai;
pub use ai::{AIStrategy, ComplexAIStrategy, DummyAIStrategy};

use crate::{screens::HelpPage, ui::UICommand};

pub mod thunder;

/// just to verify if hot-reload actually happened
pub const VERSION: u64 = 1;

/// stores the games state
pub struct Game {
	pub screen: Screen,
	pub help_page: HelpPage,
	pub world: hecs::World,
	pub assets: Assets,
	pub background_loop_start: Option<Instant>,
	#[cfg(any(debug_assertions, feature = "debug"))]
	pub particles_paused: bool,
	pub fog: particles::fog::FogState,
}

/// represents the serialized game state needed when hot-reloading (different from the actual game
/// saving mechanic!)
pub struct SerializedGame {
	/// hot-reload-persistent
	pub world_snapshot: sphynx_hecs_component::serialization::Snapshot<String>,
	pub serialized_screen: serde_json::Value,
	pub serialized_help_page: serde_json::Value,
	pub assets: Assets,
	pub background_loop_started: bool,
	#[cfg(any(debug_assertions, feature = "debug"))]
	pub particles_paused: bool,
	pub fog: particles::fog::FogState,
}

pub fn game_create(gpu_context: &mut GpuContext) -> Game {
	let config = Config::load();

	let world = hecs::World::new();

	let assets = Assets::new(gpu_context);

	Game {
		world,
		screen: Screen::create_default(config),
		help_page: HelpPage::default(),
		assets,
		background_loop_start: None,
		#[cfg(any(debug_assertions, feature = "debug"))]
		particles_paused: false,
		fog: particles::fog::FogState::default(),
	}
}

/// returns whether the game should continue running
pub fn game_update(
	game: &mut Game,
	input: &Input,
	audio: Option<&AudioManager>,
	dt: f32,
	frame: u64,
) -> bool {
	game.assets.water.update(dt);

	#[cfg(any(debug_assertions, feature = "debug"))]
	let particles_paused = game.particles_paused;
	#[cfg(not(any(debug_assertions, feature = "debug")))]
	let particles_paused = false;

	if !particles_paused {
		particles::fire::update(&mut game.world, dt);
	}

	if let Some(audio) = audio {
		let background_loop_player = audio.get_background_loop_player();

		if background_loop_player.empty() {
			background_loop_player.set_volume(0.0); // gets increased later
			background_loop_player.append(Assets::get_background_loop());

			game.background_loop_start = Some(Instant::now());
		} else {
			let background_play_time = game
				.background_loop_start
				.map(|s| s.elapsed())
				.unwrap_or(Duration::ZERO);
			// takes 2 seconds to reach 75% volume
			let background_volume = 0.75
				* (background_play_time
					.min(Duration::from_secs(2))
					.as_secs_f32()
					/ 2.0);

			background_loop_player.set_volume(background_volume);
		}
	}

	let mut continue_running = true;
	if let Some(new_screen) = game.screen.update(
		&mut continue_running,
		input,
		audio,
		&mut game.world,
		dt,
		frame,
	) {
		game.screen = new_screen;
	}

	let screen = &game.screen;
	if !particles_paused && let Some(board_size) = screen.board_size() {
		let layout = crate::board_layout::BoardLayout::new(board_size, false);
		particles::fog::update(
			&mut game.world,
			dt,
			&layout,
			|side, cell| screen.is_cell_hidden(side, cell),
			&mut game.fog,
		);
	}

	continue_running
}

pub fn game_render(game: &Game, renderer: &mut Renderer) {
	let aspect = Camera::get_aspect_from_swapchain(&renderer.swapchain_config);
	renderer.clear_draws();

	let scene = &game.assets;
	let camera = game.screen.get_camera(aspect);
	renderer.gpu_context_mut().set_uniform_fields(
		scene.camera_uniform,
		&[
			(
				"proj_view",
				camera.get_projection_view_matrix(aspect).into(),
			),
			("position", camera.position.into()),
		],
	);

	game.screen.render(renderer, game);

	game.assets.water.upload(renderer.gpu_context_mut());
	renderer.submit_draw(game.assets.water.draw_command());
}

pub fn game_egui_render(game: &mut Game, ctx: &egui::Context, audio: Option<&AudioManager>) {
	let viewport = ctx.viewport_rect();
	let aspect = Camera::get_aspect(viewport.width(), viewport.height());
	let camera = game.screen.get_camera(aspect);

	match game
		.screen
		.egui_render(ctx, &camera, audio, &mut game.world)
	{
		UICommand::None => {}
		UICommand::OpenHelpPage => game.help_page.open(),
	}

	game.help_page.egui_render(ctx);
}

#[cfg(any(feature = "debug", debug_assertions))]
pub fn game_debug_egui_render(game: &mut Game, ui: &mut egui::Ui) {
	ui.checkbox(
		&mut game.particles_paused,
		egui::RichText::new("Pause particle simulation").monospace(),
	);
	game.screen.debug_egui_render(ui);
}
