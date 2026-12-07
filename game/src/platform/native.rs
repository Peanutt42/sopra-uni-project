use crate::{Config, GameSaveFormat, GameSaveName};
use directories::ProjectDirs;
use ordermap::OrderSet;
use sphynx_logging::{debug, error};
use std::path::PathBuf;

pub const GAME_QUALIFIER_NAME: &str = "de";
pub const GAME_ORGANISATION_NAME: &str = "uni-ulm";
// with "-peter-hennig" so that there should be no name clashing with other sopra projects
pub const GAME_APPLICATION_NAME: &str = "sopra-ship-happens-hennig-peter";

fn get_project_dirs() -> ProjectDirs {
	ProjectDirs::from(
		GAME_QUALIFIER_NAME,
		GAME_ORGANISATION_NAME,
		GAME_APPLICATION_NAME,
	)
	.expect("failed to create ProjectDirs")
}

fn get_configuration_filepath() -> PathBuf {
	let project_dirs = get_project_dirs();

	let config_dir = project_dirs.config_dir();

	std::fs::create_dir_all(config_dir).expect("failed to create config dir");

	config_dir.to_path_buf().join("configuration.json")
}

/// tries to load the configuration file but returns default configuration if file loading fails
/// or parsing failed. on failure, the file is backed up with ".bak" and the default config is written
pub fn load_configuration() -> Config {
	let filepath = get_configuration_filepath();
	debug!(
		Game,
		"loading configuration file from {}",
		filepath.display()
	);
	match std::fs::read_to_string(&filepath) {
		Ok(json) => match Config::load_from_json(&json) {
			Ok(config) => {
				debug!(Game, "successfully loaded configuration file");
				return config;
			}
			Err(e) => {
				error!(
					Game,
					"configuration successfully loaded but is invalid: {e}"
				);
			}
		},
		Err(e) => {
			error!(
				Game,
				"failed to load config file at {}: {e}. using default config and overriding config file, old file will be backed up",
				filepath.display()
			);
		}
	}

	// fallback: backup invalid configuration file if exists and write default config
	let mut backup_filepath = filepath.clone();
	backup_filepath.set_extension(".json.bak");
	let _ = std::fs::rename(&filepath, backup_filepath);
	let config = Config::default();
	save_configuration(&config);
	config
}

/// will log error on failure, as there is no good error handling for this case
pub fn save_configuration(config: &Config) {
	let filepath = get_configuration_filepath();
	debug!(Game, "saving configuration file to {}", filepath.display());
	let json = config.save_to_json().expect("should always serialize");
	match std::fs::write(&filepath, json) {
		Ok(()) => debug!(
			Game,
			"successfully saved configuration file to {}",
			filepath.display()
		),
		Err(e) => error!(
			Game,
			"failed to save configuration to {}: {e}",
			filepath.display()
		),
	}
}

fn get_game_save_dir() -> PathBuf {
	let project_dirs = get_project_dirs();

	let data_dir = project_dirs.data_local_dir();

	std::fs::create_dir_all(data_dir).expect("failed to create data dir");

	data_dir.to_path_buf()
}

fn get_game_save_filepath(name: &GameSaveName) -> PathBuf {
	get_game_save_dir().join(format!("{name}.json"))
}

pub fn collect_game_saves() -> OrderSet<GameSaveName> {
	let dir_iter = match std::fs::read_dir(get_game_save_dir()) {
		Ok(dir_iter) => dir_iter,
		Err(e) => {
			error!(
				Game,
				"failed to walk game save dir: {e}, returning empty game save list"
			);
			return OrderSet::new();
		}
	};

	dir_iter
		.flatten()
		.filter_map(|entry| {
			let filepath = entry.path();
			if filepath.extension()? != "json" {
				return None;
			}
			let game_save_name =
				GameSaveName::from_str(filepath.file_stem()?.to_str()?.to_string())?;
			Some(game_save_name)
		})
		.collect()
}

pub fn read_game_save(name: &GameSaveName) -> Result<GameSaveFormat<'static>, String> {
	let filepath = get_game_save_filepath(name);
	debug!(
		Game,
		"loading game save slot {name} from {}",
		filepath.display()
	);
	match std::fs::read_to_string(&filepath) {
		Ok(json) => match GameSaveFormat::deserialize_from_json(&json) {
			Ok(game_save) => {
				debug!(Game, "successfully loaded game save slot {name}");
				Ok(game_save)
			}
			Err(e) => Err(format!("Game save slot {name} is corrupted: {e}")),
		},
		Err(e) => Err(format!(
			"Failed to load game save slot {name} from {}: {e}",
			filepath.display()
		)),
	}
}

pub fn write_game_save(name: &GameSaveName, game_save: GameSaveFormat) {
	let filepath = get_game_save_filepath(name);
	debug!(
		Game,
		"saving game save slot {name} to {}",
		filepath.display()
	);
	let json = GameSaveFormat::serialize_to_json(game_save).expect("should always serialize");
	match std::fs::write(&filepath, json) {
		Ok(()) => debug!(Game, "successfully saved game save slot {name}"),
		Err(e) => error!(
			Game,
			"failed to save game slot {name} to {}: {e}",
			filepath.display()
		),
	}
}

pub fn delete_game_save(name: &GameSaveName) {
	let filepath = get_game_save_filepath(name);

	if let Err(e) = std::fs::remove_file(&filepath) {
		error!(
			Game,
			"failed to remove game save file {}: {e}",
			filepath.display()
		);
	}
}
