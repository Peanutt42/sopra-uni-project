use crate::{
	AIStrategy, Assets, AttackOutcome, BoardState, CellState, Config, EnemyBoardView, Game,
	Position, ShipType,
	board_layout::{BoardLayout, BoardSide},
	rendering::ship_render::ship_transform,
	screens::{
		GameScreen,
		end_screen::{GameResult, GameStats, ShotStats},
		game_phase::GamePhase,
		game_screen::board_view::{self, BoardProjection, ViewState},
	},
	thunder::{Request, Response, ThunderQuery},
};
use egui::{Color32, Context, LayerId, PointerButton, Stroke};
use rand::RngExt;
use serde::{Deserialize, Serialize};
use sphynx_audio::AudioManager;
use sphynx_logging::{debug, error};
use sphynx_rendering::{Camera, DrawCommand, Renderer, Transform};
use web_time::{Duration, Instant};

const AI_THINK_DELAY: Duration = Duration::from_secs(1);

#[cfg(any(feature = "debug", debug_assertions))]
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct DebugInfo {
	cheat_show_enemy_ships: bool,
	show_ai_heatmap: bool,
	ai_heatmap: Vec<Vec<usize>>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AttackPhase {
	player_board: BoardState,
	enemy_board: BoardState,
	enemy_board_view_of_player_board: EnemyBoardView,
	turn: BoardSide,
	round: usize,
	starting_side: BoardSide,
	thunder_server_url: Option<String>,
	thunder_event_starting_round: Option<usize>,
	#[serde(default)]
	thunder_strikes_on_player: usize,
	#[serde(default)]
	thunder_strikes_on_enemy: usize,
	#[serde(skip)]
	thunder_query: Option<ThunderQuery>,
	#[serde(skip)]
	thunder_flash_pending: bool,
	/// (player_board_hit, enemy_board_hit)
	#[serde(skip)]
	thunder_flash_target: (bool, bool),
	/// if Some, the time at wich the ai is "finished calculating" (currently the delay is just
	/// artificial)
	#[serde(skip)]
	ai_timeout: Option<Instant>,
	#[cfg(any(feature = "debug", debug_assertions))]
	#[serde(skip)]
	debug_info: DebugInfo,
}
impl Clone for AttackPhase {
	fn clone(&self) -> Self {
		Self {
			player_board: self.player_board.clone(),
			enemy_board: self.enemy_board.clone(),
			enemy_board_view_of_player_board: self.enemy_board_view_of_player_board.clone(),
			turn: self.turn,
			round: self.round,
			starting_side: self.starting_side,
			thunder_server_url: self.thunder_server_url.clone(),
			thunder_event_starting_round: self.thunder_event_starting_round,
			thunder_strikes_on_player: self.thunder_strikes_on_player,
			thunder_strikes_on_enemy: self.thunder_strikes_on_enemy,
			thunder_query: None, // cannot be cloned, clone simply needs to query again
			thunder_flash_pending: false,
			thunder_flash_target: (false, false),
			ai_timeout: self.ai_timeout,
			#[cfg(any(feature = "debug", debug_assertions))]
			debug_info: self.debug_info.clone(),
		}
	}
}
impl AttackPhase {
	pub const CELL_COLOR_HIT: egui::Color32 =
		Color32::from_rgba_unmultiplied_const(230, 60, 60, 110);
	pub const CELL_COLOR_MISS: egui::Color32 =
		Color32::from_rgba_unmultiplied_const(70, 130, 220, 70);

	pub fn new(
		player_board: BoardState,
		enemy_board: BoardState,
		starting_side: BoardSide,
		thunder_server_url: Option<String>,
		thunder_event_starting_round: Option<usize>,
	) -> Self {
		let board_size = player_board.board_size();
		assert_eq!(board_size, enemy_board.board_size());

		let mut phase = Self {
			player_board,
			enemy_board,
			enemy_board_view_of_player_board: EnemyBoardView::new(board_size),
			turn: starting_side,
			starting_side,
			round: 0,
			thunder_query: None,
			thunder_flash_pending: false,
			thunder_flash_target: (false, false),
			thunder_server_url,
			thunder_event_starting_round,
			thunder_strikes_on_player: 0,
			thunder_strikes_on_enemy: 0,
			ai_timeout: None,
			#[cfg(any(feature = "debug", debug_assertions))]
			debug_info: DebugInfo {
				cheat_show_enemy_ships: false,
				show_ai_heatmap: false,
				ai_heatmap: Vec::new(),
			},
		};

		phase.try_query_thunder();

		phase
	}

	pub fn render(&self, renderer: &mut Renderer, game: &Game) {
		let layout = BoardLayout::new(self.player_board.board_size(), false);

		let collect_ship_transforms = |ship_type: ShipType| {
			self.player_board
				.ships()
				.iter()
				.filter(|ship| ship.ship_type() == ship_type)
				.map(|ship| {
					ship_transform(
						ship,
						BoardSide::Player,
						&layout,
						game.assets.get_model_bounds_for_ship_type(ship.ship_type()),
					)
				})
				.chain({
					#[cfg(any(feature = "debug", debug_assertions))]
					let ships: Box<
						dyn std::iter::Iterator<Item = &crate::Ship>,
					> = if self.debug_info.cheat_show_enemy_ships {
						Box::new(self.enemy_board.ships().iter())
					} else {
						Box::new(self.enemy_board.get_all_sunken_ships())
					};
					#[cfg(not(any(feature = "debug", debug_assertions)))]
					let ships = self.enemy_board.get_all_sunken_ships();
					ships.filter(|s| s.ship_type() == ship_type).map(|ship| {
						ship_transform(
							ship,
							BoardSide::Enemy,
							&layout,
							game.assets.get_model_bounds_for_ship_type(ship.ship_type()),
						)
					})
				})
				.collect::<Vec<_>>()
		};

		let explorer_ship_transforms = collect_ship_transforms(ShipType::Explorer);
		let cruiser_ship_transforms = collect_ship_transforms(ShipType::Cruiser);
		let mothership_transforms = collect_ship_transforms(ShipType::Mothership);

		renderer.set_instances(
			game.assets.explorer_ship_instances,
			explorer_ship_transforms
				.iter()
				.map(Transform::to_model_instance_data)
				.collect(),
		);
		renderer.set_instances(
			game.assets.cruiser_ship_instances,
			cruiser_ship_transforms
				.iter()
				.map(Transform::to_model_instance_data)
				.collect(),
		);
		renderer.set_instances(
			game.assets.mothership_instances,
			mothership_transforms
				.iter()
				.map(Transform::to_model_instance_data)
				.collect(),
		);

		renderer.submit_draw(
			DrawCommand::new(game.assets.default_shader, game.assets.explorer_ship_mesh)
				.with_instances(game.assets.explorer_ship_instances)
				.with_named_bind_group("camera", game.assets.camera_bind_group)
				.with_named_bind_group("light", game.assets.light_bind_group),
		);
		renderer.submit_draw(
			DrawCommand::new(game.assets.default_shader, game.assets.cruiser_ship_mesh)
				.with_instances(game.assets.cruiser_ship_instances)
				.with_named_bind_group("camera", game.assets.camera_bind_group)
				.with_named_bind_group("light", game.assets.light_bind_group),
		);
		renderer.submit_draw(
			DrawCommand::new(game.assets.default_shader, game.assets.mothership_mesh)
				.with_instances(game.assets.mothership_instances)
				.with_named_bind_group("camera", game.assets.camera_bind_group)
				.with_named_bind_group("light", game.assets.light_bind_group),
		);

		let bounds = game.assets.particle_bounds.size();
		let model_diameter = bounds.x.max(bounds.y).max(bounds.z);
		let mut particle_instances = crate::particles::fire::instances(&game.world, model_diameter);
		particle_instances.extend(crate::particles::fog::instances(
			&game.world,
			model_diameter,
		));
		let particle_count = particle_instances.len();
		renderer.set_instances(game.assets.particle_instances, particle_instances);
		if particle_count > 0 {
			renderer.submit_draw(
				DrawCommand::new(game.assets.particle_shader, game.assets.particle_mesh)
					.with_instances(game.assets.particle_instances)
					.with_named_bind_group("camera", game.assets.camera_bind_group),
			);
		}
	}

	/// cells hidden by fog are the enemy cells the player has not attacked yet
	pub fn is_cell_hidden(&self, side: BoardSide, cell: Position) -> bool {
		match side {
			BoardSide::Player => false,
			BoardSide::Enemy => !self.enemy_board.was_cell_attacked(cell),
		}
	}

	pub fn egui_render(
		game_screen: &mut GameScreen,
		ctx: &Context,
		camera: &Camera,
		audio: Option<&AudioManager>,
		hecs_world: &mut hecs::World,
	) {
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

		let enemy_counts = crate::ui::remaining_ship_counts(config, &attack_phase.enemy_board);
		let player_counts = crate::ui::remaining_ship_counts(config, &attack_phase.player_board);
		egui::Area::new(egui::Id::unique("attack_enemy_ship_overview"))
			.anchor(egui::Align2::LEFT_TOP, egui::vec2(20.0, 170.0))
			.show(ctx, |ui| {
				crate::ui::ship_overview_ui(ui, &enemy_counts);
			});
		egui::Area::new(egui::Id::unique("attack_player_ship_overview"))
			.anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-20.0, -20.0))
			.show(ctx, |ui| {
				crate::ui::ship_overview_ui(ui, &player_counts);
			});

		let projection = BoardProjection::new(camera, ctx.viewport_rect());
		let layout = BoardLayout::new(attack_phase.player_board.board_size(), false);

		let can_attack = attack_phase.turn == BoardSide::Player && game_result.is_none();
		let hovered = if can_attack {
			let hovered = board_view::hovered_cell(ctx, &projection, &layout, BoardSide::Enemy)
				.filter(|&cell| !attack_phase.enemy_board.was_cell_attacked(cell));
			if !ctx.egui_wants_pointer_input()
				&& ctx.input(|input| input.pointer.button_pressed(PointerButton::Primary))
				&& let Some(cell) = hovered
			{
				*game_result = attack_phase.attack(
					BoardSide::Player,
					cell,
					false,
					audio,
					hecs_world,
					#[cfg(any(feature = "debug", debug_assertions))]
					config,
				);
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
				*game_result = attack_phase.run_ai_turn(config, ai_strategy, audio, hecs_world);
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
			#[cfg(any(feature = "debug", debug_assertions))]
			if side == BoardSide::Player && attack_phase.debug_info.show_ai_heatmap {
				use crate::EnemyCellView;
				let enemy_board_view = &attack_phase.enemy_board_view_of_player_board;

				let max_score = attack_phase
					.debug_info
					.ai_heatmap
					.iter()
					.enumerate()
					.flat_map(|(x, column)| {
						column.iter().enumerate().filter_map(move |(y, score)| {
							let cell = Position::new(x as i32, y as i32);
							if enemy_board_view.get_cell_info(cell) == EnemyCellView::Unknown {
								Some(*score)
							} else {
								None
							}
						})
					})
					.max()
					.unwrap_or(0);

				for (x, column) in attack_phase.debug_info.ai_heatmap.iter().enumerate() {
					for (y, &score) in column.iter().enumerate() {
						let cell = Position::new(x as i32, y as i32);
						let color = if board.get_attacked_ship_at(cell).is_some() {
							Self::CELL_COLOR_HIT
						} else {
							Color32::from_rgba_unmultiplied(
								0,
								255,
								0,
								((score as f32 / max_score as f32) * 255.0) as u8,
							)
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
				continue;
			}

			for cell in board.get_attacked_cells() {
				let color = if board.get_attacked_ship_at(cell).is_some() {
					Self::CELL_COLOR_HIT
				} else {
					Self::CELL_COLOR_MISS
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

	#[cfg(any(feature = "debug", debug_assertions))]
	pub fn debug_egui_render(game_screen: &mut GameScreen, ui: &mut egui::Ui) {
		use egui::RichText;

		let GamePhase::Attack(attack_phase) = &mut game_screen.phase else {
			return;
		};

		ui.checkbox(
			&mut attack_phase.debug_info.cheat_show_enemy_ships,
			RichText::new("Cheat show enemy ships").monospace(),
		);
		ui.checkbox(
			&mut attack_phase.debug_info.show_ai_heatmap,
			RichText::new("Debug show AI heatmap").monospace(),
		);
	}

	pub fn update(
		&mut self,
		audio: Option<&AudioManager>,
		hecs_world: &mut hecs::World,
		#[cfg(any(feature = "debug", debug_assertions))] config: &Config,
	) -> Option<GameResult> {
		if let Some(query) = &mut self.thunder_query
			&& let Some(result) = query.poll()
		{
			match result {
				Ok([first_response, second_response]) => {
					debug!(
						Game,
						"thunder event responses from server: {first_response:?} (on enemy field), {second_response:?} (on player field)"
					);

					if let Some(audio) = audio {
						let mut thunder_strikes = 0;
						if matches!(first_response, Response::LightningStruck { .. }) {
							thunder_strikes += 1;
						}
						if matches!(second_response, Response::LightningStruck { .. }) {
							thunder_strikes += 1;
						}
						if thunder_strikes != 0 {
							let count_multiplier = if thunder_strikes == 2 { 1.5 } else { 1.0 };
							let volume = rand::rng().random_range(0.7..1.4) * count_multiplier;
							let speed = rand::rng().random_range(0.8..1.2);
							debug!(
								Audio,
								"playing thunder sound ({thunder_strikes} strikes): volume={volume}, speed={speed}"
							);
							audio.play_effect(Assets::get_thunder_clap_sound(), volume, speed);
						}
					}

					if let Some(result) = self.handle_thunder_response(
						audio,
						first_response,
						second_response,
						hecs_world,
						#[cfg(any(feature = "debug", debug_assertions))]
						config,
					) {
						return Some(result);
					}
				}
				Err(e) => {
					error!(Game, "ThunderQuery failed: {e}");
				}
			}
			self.thunder_query = None;
		}

		None
	}

	/// carries out a attack from attacker side on cell.
	/// callers are responsible to guarantee that cell is a valid attack cell
	/// (function panics at invalid cell, player ui and ai algorithm should guarantee valid attack cells)
	#[must_use]
	fn attack(
		&mut self,
		attacker: BoardSide,
		cell: Position,
		was_thunder: bool,
		audio: Option<&AudioManager>,
		hecs_world: &mut hecs::World,
		#[cfg(any(feature = "debug", debug_assertions))] config: &Config,
	) -> Option<GameResult> {
		let layout = BoardLayout::new(self.player_board.board_size(), false);
		let board_being_attacked = match attacker {
			BoardSide::Player => &mut self.enemy_board,
			BoardSide::Enemy => &mut self.player_board,
		};
		let cell_state = board_being_attacked
			.attack(cell, was_thunder)
			.expect("invalid attack was performed (out-of-bounds or already attacked)");
		let hit = cell_state.is_hit();

		if let Some(audio) = audio {
			if cell_state == CellState::SunkenShip {
				let count = board_being_attacked
					.get_attacked_ship_at(cell)
					.unwrap()
					.ship_type()
					.cell_count();

				// play alarm for the length of the ship
				audio.play_effect_custom(|player| {
					for _ in 0..count {
						player.append(Assets::get_alarm_sound());
					}
					player.play();
				});

				debug!(
					Audio,
					"playing alarm sound {count} times as ship was sunken"
				);
			}
			if hit {
				debug!(Audio, "playing explosion sound");
				audio.play_effect(Assets::get_explosion_sound(), 1.0, 1.0);
			}
		}
		if hit {
			let attacked_side = match attacker {
				BoardSide::Player => BoardSide::Enemy,
				BoardSide::Enemy => BoardSide::Player,
			};
			crate::particles::fire::spawn_hit(hecs_world, layout.cell_center(attacked_side, cell));
		}

		if attacker == BoardSide::Enemy {
			// cell_state is Err if attack was invalid (position out of bounds or already attacked)
			let attack_result = if hit {
				let mut sunken_ship = self.player_board.get_attacked_ship_at(cell).cloned();
				if cell_state != CellState::SunkenShip {
					sunken_ship = None;
				}
				AttackOutcome::Hit { sunken_ship }
			} else {
				AttackOutcome::Water
			};
			self.enemy_board_view_of_player_board
				.add_attack_result(cell, attack_result);

			#[cfg(any(feature = "debug", debug_assertions))]
			{
				use crate::ComplexAIStrategy;

				self.debug_info.ai_heatmap = ComplexAIStrategy::build_heatmap(
					config,
					&self.enemy_board_view_of_player_board,
				);
			}
		}

		if !was_thunder {
			self.turn = match (attacker, hit) {
				(BoardSide::Player, true) | (BoardSide::Enemy, false) => BoardSide::Player,
				_ => BoardSide::Enemy,
			};
		}

		if self.turn == BoardSide::Enemy {
			self.ai_timeout = Some(Instant::now() + AI_THINK_DELAY);
		}

		if !was_thunder && !hit && attacker != self.starting_side {
			self.try_query_thunder();

			self.round += 1;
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
	fn run_ai_turn(
		&mut self,
		config: &Config,
		ai: &mut impl AIStrategy,
		audio: Option<&AudioManager>,
		hecs_world: &mut hecs::World,
	) -> Option<GameResult> {
		let cell_count = self.player_board.board_size().get_volume();
		if self.player_board.get_attacked_cells().count() >= cell_count {
			self.turn = BoardSide::Player;
			return None;
		}

		let ai_choose_start = Instant::now();
		let cell = ai.choose_cell_to_attack(config, &self.enemy_board_view_of_player_board);
		let ai_choose_duration = Instant::now() - ai_choose_start;
		debug!(
			Game,
			"AI took {ai_choose_duration:?} to choose cell to attack"
		);

		self.attack(
			BoardSide::Enemy,
			cell,
			false,
			audio,
			hecs_world,
			#[cfg(any(feature = "debug", debug_assertions))]
			config,
		)
	}

	fn try_query_thunder(&mut self) {
		let Some(url) = &self.thunder_server_url else {
			return;
		};

		if self
			.thunder_event_starting_round
			.as_ref()
			.map(|&r| self.round >= r)
			.unwrap_or(true)
		{
			let query = ThunderQuery::new(
				url.clone(),
				Request {
					board_size: self.player_board.board_size(),
				},
			);
			match query {
				Ok(query) => self.thunder_query = Some(query),
				Err(e) => error!(
					Game,
					"failed to create thunder query for this round: {e}, trying again next round"
				),
			}
		}
	}

	fn handle_thunder_response(
		&mut self,
		audio: Option<&AudioManager>,
		first_response: Response,
		second_response: Response,
		hecs_world: &mut hecs::World,
		#[cfg(any(feature = "debug", debug_assertions))] config: &Config,
	) -> Option<GameResult> {
		let enemy_hit = matches!(&first_response, Response::LightningStruck { .. });
		let player_hit = matches!(&second_response, Response::LightningStruck { .. });
		if enemy_hit {
			self.thunder_strikes_on_enemy += 1;
		}
		if player_hit {
			self.thunder_strikes_on_player += 1;
		}
		self.thunder_flash_target = (enemy_hit, player_hit);
		self.thunder_flash_pending = self.thunder_flash_target.0 || self.thunder_flash_target.1;

		for cell in first_response.get_affected_cells(&self.enemy_board.board_size()) {
			if !self.enemy_board.was_cell_attacked(cell)
				&& let Some(result) = self.attack(
					BoardSide::Player,
					cell,
					true,
					audio,
					hecs_world,
					#[cfg(any(feature = "debug", debug_assertions))]
					config,
				) {
				return Some(result);
			}
		}

		for cell in second_response.get_affected_cells(&self.player_board.board_size()) {
			if !self.player_board.was_cell_attacked(cell)
				&& let Some(result) = self.attack(
					BoardSide::Enemy,
					cell,
					true,
					audio,
					hecs_world,
					#[cfg(any(feature = "debug", debug_assertions))]
					config,
				) {
				return Some(result);
			}
		}

		None
	}

	/// (player_board_hit, enemy_board_hit)
	pub fn consume_thunder_flash(&mut self) -> (bool, bool) {
		if !self.thunder_flash_pending {
			self.thunder_flash_target = (false, false);
		}
		self.thunder_flash_pending = false;
		self.thunder_flash_target
	}

	pub fn stats(&self) -> GameStats {
		GameStats {
			rounds: self.round.max(1),
			thunder_strikes_on_player: self.thunder_strikes_on_player,
			thunder_strikes_on_enemy: self.thunder_strikes_on_enemy,
			thunder_cells_on_player: self.player_board.get_attacked_cells_by_thunder().count(),
			thunder_cells_on_enemy: self.enemy_board.get_attacked_cells_by_thunder().count(),
			// the player attacks the enemy board and vice versa
			player: shot_stats(&self.enemy_board),
			enemy: shot_stats(&self.player_board),
		}
	}

	pub fn get_title(&self) -> String {
		match self.turn {
			BoardSide::Player => "Attack phase: your turn".to_string(),
			BoardSide::Enemy => "Attack phase: enemy turn".to_string(),
		}
	}
}

fn shot_stats(board: &BoardState) -> ShotStats {
	let mut stats = ShotStats::default();
	for cell in board.get_attacked_cells_by_player() {
		stats.shots += 1;
		if board.get_attacked_ship_at(cell).is_some() {
			stats.hits += 1;
		}
	}
	stats
}
