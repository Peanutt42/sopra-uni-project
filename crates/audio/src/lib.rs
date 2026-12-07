use rodio::{MixerDeviceSink, Player};
use sphynx_logging::info;

pub struct AudioManager {
	#[allow(unused)]
	device: MixerDeviceSink,
	background_loop_player: Player,
}
impl Default for AudioManager {
	fn default() -> Self {
		Self::new()
	}
}
impl AudioManager {
	pub fn new() -> Self {
		let mut device = rodio::DeviceSinkBuilder::open_default_sink()
			.expect("failed to open default audio output");
		device.log_on_drop(false); // bound to AudioManager

		let cfg = device.config();
		info!(
			Game,
			"Audio device: channels={}, rate={}, format={}",
			cfg.channel_count(),
			cfg.sample_rate(),
			cfg.sample_format()
		);

		let background_loop_player = Player::connect_new(device.mixer());

		Self {
			device,
			background_loop_player,
		}
	}

	pub fn get_background_loop_player(&self) -> &Player {
		&self.background_loop_player
	}
}
