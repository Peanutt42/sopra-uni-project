#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(not(target_arch = "wasm32"))]
pub use native::{
	collect_game_saves, delete_game_save, load_configuration, read_game_save, save_configuration,
	write_game_save,
};

#[cfg(target_arch = "wasm32")]
mod web;
#[cfg(target_arch = "wasm32")]
pub use web::{
	collect_game_saves, delete_game_save, load_configuration, read_game_save, save_configuration,
	write_game_save,
};
