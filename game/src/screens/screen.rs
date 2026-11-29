use serde::{Deserialize, Serialize};
use sphynx_input::Input;
use sphynx_rendering::{Camera, Renderer};

use crate::{
	Config,
	screens::{GameScreen, StartScreen},
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Screen {
	Start(StartScreen),
	Game(Box<GameScreen>),
}
impl Screen {
	pub fn create_default(config: Config) -> Self {
		Self::Start(StartScreen::new(config))
	}

	/// updates the screen and returns a new screen optionally if the screen should change
	pub fn update(
		&mut self,
		continue_running: &mut bool,
		input: &Input,
		dt: f32,
		frame: u64,
	) -> Option<Screen> {
		match self {
			Self::Start(start) => start.update(continue_running, input, dt, frame),
			Self::Game(game) => game.update(input, dt, frame),
		}
	}

	pub fn render(&self, renderer: &mut Renderer, game: &crate::Game) {
		match self {
			Self::Start(start) => start.render(renderer, game),
			Self::Game(screen) => screen.render(renderer, game),
		}
	}

	pub fn egui_render(&mut self, ctx: &egui::Context, camera: &Camera) {
		match self {
			Self::Start(start) => start.egui_render(ctx),
			Self::Game(game) => game.egui_render(ctx, camera),
		}
	}

	pub fn get_camera(&self, aspect_ratio: f32) -> Camera {
		match self {
			Self::Start(start) => start.get_camera(),
			Self::Game(game) => game.get_camera(aspect_ratio),
		}
	}
}
