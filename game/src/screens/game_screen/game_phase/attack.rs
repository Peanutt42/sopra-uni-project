use crate::{
	AIStrategy, BoardState, Config, Game, Position,
	board_layout::{BoardLayout, BoardSide},
	rendering::ship_render::ship_transform,
	screens::{
		GameScreen,
		end_screen::GameResult,
		game_phase::GamePhase,
		game_screen::board_view::{self, BoardProjection, ViewState},
	},
};
use egui::{Color32, Context, LayerId, PointerButton, Stroke};
use serde::{Deserialize, Serialize};
use sphynx_rendering::{Camera, DrawCommand, Renderer, Transform};
use web_time::{Duration, Instant};

const AI_THINK_DELAY: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttackPhase {
	player_board: BoardState,
	enemy_board: BoardState,
	turn: BoardSide,
	/// if Some, the time at wich the ai is "finished calculating" (currently the delay is just
	/// artificial)
	#[serde(skip)]
	ai_timeout: Option<Instant>,
}

impl AttackPhase {
	pub fn new(player_board: BoardState, enemy_board: BoardState) -> Self {
		Self {
			player_board,
			enemy_board,
			turn: BoardSide::Player, // TODO: maybe randomize this?
			ai_timeout: None,
		}
	}

	pub fn render(&self, renderer: &mut Renderer, game: &Game) {
		let bounds = game.assets.ship_bounds;
		let layout = BoardLayout::new(self.player_board.field_size, false);

		let ship_transforms = self
			.player_board
			.ships
			.iter()
			.map(|ship| ship_transform(ship, BoardSide::Player, &layout, &bounds))
			.chain(
				self.enemy_board
					.get_all_sunken_ships()
					.map(|ship| ship_transform(ship, BoardSide::Enemy, &layout, &bounds)),
			)
			.collect::<Vec<_>>();

		let scene = game.assets;
		renderer.set_instances(
			scene.ship_instances,
			ship_transforms
				.iter()
				.map(Transform::to_model_instance_data)
				.collect(),
		);

		renderer.submit_draw(
			DrawCommand::new(scene.default_shader, game.assets.ship_mesh)
				.with_instances(scene.ship_instances)
				.with_named_bind_group("camera", scene.camera_bind_group)
				.with_named_bind_group("light", scene.light_bind_group),
		);

		renderer.gpu_context_mut().set_uniform_fields(
			scene.light_uniform,
			&[
				("position", [0.0, 20.0, 0.0].into()),
				("color", [0.05, 0.38, 0.5].into()),
			],
		);
	}

	pub fn egui_render(game_screen: &mut GameScreen, ctx: &Context, camera: &Camera) {
		let GameScreen {
			phase,
			config,
			ai_strategy,
			game_result,
			..
		} = game_screen;
		let GamePhase::Attack(attack_phase) = phase else {
			return;
		};

		let projection = BoardProjection::new(camera, ctx.viewport_rect());
		let layout = BoardLayout::new(attack_phase.player_board.field_size, false);

		let can_attack = attack_phase.turn == BoardSide::Player && game_result.is_none();
		let hovered = if can_attack {
			let hovered = board_view::hovered_cell(ctx, &projection, &layout, BoardSide::Enemy)
				.filter(|cell| !attack_phase.enemy_board.attacked_cells.contains(cell));
			if !ctx.egui_wants_pointer_input()
				&& ctx.input(|input| input.pointer.button_pressed(PointerButton::Primary))
				&& let Some(cell) = hovered
			{
				*game_result = attack_phase.attack(BoardSide::Player, cell);
			}
			hovered
		} else {
			None
		};

		// artificial ai "thinking" delay
		if attack_phase.turn == BoardSide::Enemy && game_result.is_none() {
			if let Some(ai_timeout) = attack_phase.ai_timeout
				&& Instant::now() >= ai_timeout
			{
				attack_phase.ai_timeout = None;
			}

			if attack_phase.ai_timeout.is_none() {
				*game_result = attack_phase.run_ai_turn(config, ai_strategy);
			}
		}

		// the attack or AI turn might have ended the players turn in this frame
		let hovered =
			hovered.filter(|_| attack_phase.turn == BoardSide::Player && game_result.is_none());

		board_view::draw(
			ctx,
			&projection,
			&layout,
			ViewState {
				hovered_cell: hovered,
				preview: None,
				is_attack_phase: true,
				can_attack,
				show_tray_label: false,
			},
		);

		let painter = ctx.layer_painter(LayerId::background());
		for (board, side) in [
			(&attack_phase.enemy_board, BoardSide::Enemy),
			(&attack_phase.player_board, BoardSide::Player),
		] {
			for &cell in &board.attacked_cells {
				let color = if board.ship_at(cell).is_some() {
					Color32::from_rgba_unmultiplied(230, 60, 60, 170)
				} else {
					Color32::from_rgba_unmultiplied(70, 130, 220, 120)
				};
				board_view::draw_cell(
					&painter,
					&projection,
					&layout,
					side,
					cell,
					color,
					Stroke::NONE,
				);
			}
		}
	}

	#[must_use]
	fn attack(&mut self, attacker: BoardSide, cell: Position) -> Option<GameResult> {
		let hit = match attacker {
			BoardSide::Player => self.enemy_board.attack(cell),
			BoardSide::Enemy => self.player_board.attack(cell),
		}
		.map(|r| r.is_hit())
		.unwrap_or(false);

		self.turn = match (attacker, hit) {
			(BoardSide::Player, true) | (BoardSide::Enemy, false) => BoardSide::Player,
			_ => BoardSide::Enemy,
		};

		if self.turn == BoardSide::Enemy {
			self.ai_timeout = Some(Instant::now() + AI_THINK_DELAY);
		}

		if hit {
			if self.enemy_board.all_ships_sunk() {
				return Some(GameResult::PlayerWon);
			} else if self.player_board.all_ships_sunk() {
				return Some(GameResult::AIWon);
			}
		}
		None
	}

	/// fires a single shot. if that shot is a hit then the AIs turn stays and the ai takes another shot (after the artificial delay)
	#[must_use]
	fn run_ai_turn(&mut self, config: &Config, ai: &mut impl AIStrategy) -> Option<GameResult> {
		let cell_count = self.player_board.field_size.x * self.player_board.field_size.y;
		if self.player_board.attacked_cells.len() >= cell_count {
			self.turn = BoardSide::Player;
			return None;
		}

		let cell = ai.choose_cell_to_attack(config, |position| {
			self.player_board.enemy_view_of_cell_state(position)
		});
		self.attack(BoardSide::Enemy, cell)
	}

	pub fn get_title(&self) -> String {
		match self.turn {
			BoardSide::Player => "Attack phase: your turn".to_string(),
			BoardSide::Enemy => "Attack phase: enemy turn".to_string(),
		}
	}
}
