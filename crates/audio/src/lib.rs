use std::{cell::RefCell, io::Cursor};

use rodio::{
	Decoder, MixerDeviceSink, Player,
	cpal::{self, traits::HostTrait},
};
use sphynx_logging::{error, info};

pub struct AudioManager {
	#[allow(unused)]
	device: MixerDeviceSink,
	background_loop_player: Player,
	effect_players: RefCell<Vec<Player>>,
}
impl Default for AudioManager {
	fn default() -> Self {
		Self::new()
	}
}
impl AudioManager {
	pub fn new() -> Self {
		let default_device = cpal::default_host()
			.default_output_device()
			.expect("failed to find default audio output device");

		let mut device = rodio::DeviceSinkBuilder::from_device(default_device)
			.expect("failed to find parameter for default audio output device")
			.with_error_callback(move |e| {
				error!(Audio, "rodio error: {e}");
			})
			.open_sink_or_fallback()
			.expect("failed to open default audio output device");
		device.log_on_drop(false); // bound to AudioManager

		let cfg = device.config();
		info!(
			Audio,
			"Audio device: channels={}, rate={}, format={}",
			cfg.channel_count(),
			cfg.sample_rate(),
			cfg.sample_format()
		);

		let background_loop_player = Player::connect_new(device.mixer());

		Self {
			device,
			background_loop_player,
			effect_players: RefCell::new(Vec::new()),
		}
	}

	pub fn get_background_loop_player(&self) -> &Player {
		&self.background_loop_player
	}

	pub fn play_effect(&self, source: Decoder<Cursor<&'static [u8]>>, volume: f32, speed: f32) {
		self.play_effect_custom(|player| {
			player.set_volume(volume);
			player.set_speed(speed);
			player.append(source);
			player.play();
		});
	}

	pub fn play_effect_custom(&self, build: impl FnOnce(&Player)) {
		let mut players = self.effect_players.borrow_mut();
		players.retain(|p| !p.empty());

		let player = Player::connect_new(self.device.mixer());
		build(&player);
		players.push(player);
	}
}
