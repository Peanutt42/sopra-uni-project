use crate::{
	BoardSize, Config, Position,
	board_layout::BoardSide,
	screens::{EndScreen, GameScreen, StartScreen},
	ui::UICommand,
};
use serde::{Deserialize, Serialize};
use sphynx_audio::AudioManager;
use sphynx_input::Input;
use sphynx_rendering::{Camera, Renderer};

#[derive(Serialize, Deserialize)]
pub enum Screen {
	Start(Box<StartScreen>),
	Game(Box<GameScreen>),
	End(Box<EndScreen>),
}
impl Screen {
	pub fn create_default(config: Config) -> Self {
		Self::Start(Box::new(StartScreen::new(config)))
	}

	/// updates the screen and returns a new screen optionally if the screen should change
	pub fn update(
		&mut self,
		continue_running: &mut bool,
		input: &Input,
		audio: Option<&AudioManager>,
		hecs_world: &mut hecs::World,
		dt: f32,
		frame: u64,
	) -> Option<Screen> {
		match self {
			Self::Start(start) => start.update(continue_running, input, hecs_world, dt, frame),
			Self::Game(game) => game.update(input, audio, hecs_world, dt, frame),
			Self::End(end) => end.update(input, dt, frame),
		}
	}

	/// board size used by fog particles, if the current screen has a board
	pub fn board_size(&self) -> Option<BoardSize> {
		match self {
			Self::Game(game) => Some(game.board_size()),
			_ => None,
		}
	}

	/// whether a cell is currently covered by fog
	pub fn is_cell_hidden(&self, side: BoardSide, cell: Position) -> bool {
		match self {
			Self::Game(game) => game.is_cell_hidden(side, cell),
			_ => false,
		}
	}

	pub fn render(&self, renderer: &mut Renderer, game: &crate::Game) {
		match self {
			Self::Start(start) => start.render(renderer, game),
			Self::Game(screen) => screen.render(renderer, game),
			Self::End(end) => end.render(renderer, game),
		}
	}

	#[must_use]
	pub fn egui_render(
		&mut self,
		ctx: &egui::Context,
		camera: &Camera,
		audio: Option<&AudioManager>,
		hecs_world: &mut hecs::World,
	) -> UICommand {
		match self {
			Self::Start(start) => start.egui_render(ctx),
			Self::Game(game) => game.egui_render(ctx, camera, audio, hecs_world),
			Self::End(end) => end.egui_render(ctx),
		}
	}

	#[cfg(any(feature = "debug", debug_assertions))]
	pub fn debug_egui_render(&mut self, ui: &mut egui::Ui) {
		if let Self::Game(game) = self {
			game.debug_egui_render(ui)
		}
	}

	pub fn get_camera(&self, aspect_ratio: f32) -> Camera {
		match self {
			Self::Start(start) => start.get_camera(),
			Self::Game(game) => game.get_camera(aspect_ratio),
			Self::End(end) => end.get_camera(),
		}
	}
}
