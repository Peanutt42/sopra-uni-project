use crate::Config;
use crate::{GameSaveFormat, GameSaveName};
use ordermap::OrderSet;
use sphynx_logging::{debug, error};

const LOCAL_STORAGE_CONFIG_ITEM_KEY: &str = "config";
// saved as json, array of GameSaveName
const LOCAL_STORAGE_GAME_SAVES_ITEM_KEY: &str = "game_saves";

/// tries to load the configuration from localStorage, using default on failure
pub fn load_configuration() -> Config {
	match load_configuration_impl() {
		Ok(config) => {
			debug!(Game, "successfully loaded configuration");
			config
		}
		Err(e) => {
			error!(
				Game,
				"failed to load configuration: {e}. using default configuration instead"
			);
			let config = Config::default();
			save_configuration(&config);
			config
		}
	}
}

/// will log error on failure, as there is no good error handling for this case
pub fn save_configuration(config: &Config) {
	debug!(Game, "saving configuration to localStorage");
	match get_local_storage() {
		Ok(local_storage) => {
			let json = config.save_to_json().expect("should always serialize");
			match local_storage.set_item(LOCAL_STORAGE_CONFIG_ITEM_KEY, &json) {
				Ok(()) => debug!(Game, "successfully saved configuration to localStorage"),
				Err(e) => error!(
					Game,
					"failed to save configuration to localStorage: {}",
					js_value_to_string(&e)
				),
			}
		}
		Err(e) => error!(Game, "{e}"),
	}
}

fn load_configuration_impl() -> Result<Config, String> {
	debug!(Game, "loading configuration file from localStorage");

	let local_storage = get_local_storage()?;

	match local_storage.get_item(LOCAL_STORAGE_CONFIG_ITEM_KEY) {
		Ok(Some(json)) => {
			Config::load_from_json(&json).map_err(|e| format!("failed to load config: {e}"))
		}
		Ok(None) => Err("no configuration present".to_string()),
		Err(e) => Err(format!(
			"failed to load configuration: {}",
			js_value_to_string(&e)
		)),
	}
}

pub fn collect_game_saves() -> OrderSet<GameSaveName> {
	let local_storage = match get_local_storage() {
		Ok(local_storage) => local_storage,
		Err(e) => {
			error!(Game, "failed to get localStorage: {e}");
			return OrderSet::new();
		}
	};

	match local_storage.get_item(LOCAL_STORAGE_GAME_SAVES_ITEM_KEY) {
		Ok(Some(json)) => serde_json::from_str(&json).unwrap_or_else(|e| {
			error!(
				Game,
				"game saves list of saves corrupted, returning no saves: {e}"
			);
			OrderSet::new()
		}),
		Ok(None) => OrderSet::new(),
		Err(e) => {
			error!(
				Game,
				"failed to collect game saves: {}",
				js_value_to_string(&e)
			);
			OrderSet::new()
		}
	}
}

fn save_game_save_list(game_saves: &OrderSet<GameSaveName>) {
	let local_storage = match get_local_storage() {
		Ok(local_storage) => local_storage,
		Err(e) => {
			error!(Game, "failed to get localStorage: {e}");
			return;
		}
	};

	let json_array = match serde_json::to_string(&game_saves) {
		Ok(json_array) => json_array,
		Err(e) => {
			error!(Game, "failed to serialize game_saves to json: {e}");
			return;
		}
	};

	if let Err(e) = local_storage.set_item(LOCAL_STORAGE_GAME_SAVES_ITEM_KEY, &json_array) {
		error!(
			Game,
			"failed to save game_saves list to localStorage: {}",
			js_value_to_string(&e)
		);
	}
}

fn get_local_storage_item_key_for_game_save_name(name: &GameSaveName) -> String {
	format!("game_save_{}", name.get_str())
}

pub fn read_game_save(name: &GameSaveName) -> Result<GameSaveFormat<'static>, String> {
	let local_storage = get_local_storage()?;

	match local_storage.get_item(&get_local_storage_item_key_for_game_save_name(name)) {
		Ok(Some(json)) => GameSaveFormat::deserialize_from_json(&json).map_err(|e| e.to_string()),
		Ok(None) => Err(format!("no game save named {name} found")),
		Err(e) => Err(js_value_to_string(&e)),
	}
}

pub fn write_game_save(name: &GameSaveName, game_save: GameSaveFormat) {
	let local_storage = match get_local_storage() {
		Ok(local_storage) => local_storage,
		Err(e) => {
			error!(Game, "failed to get localStorage: {e}");
			return;
		}
	};

	let json = match GameSaveFormat::serialize_to_json(game_save) {
		Ok(json) => json,
		Err(e) => {
			error!(Game, "failed to serialize game save to json: {e}");
			return;
		}
	};

	let local_storage_item_key = get_local_storage_item_key_for_game_save_name(name);

	let mut game_saves = collect_game_saves();
	game_saves.insert(name.clone());
	save_game_save_list(&game_saves);

	if let Err(e) = local_storage.set_item(&local_storage_item_key, &json) {
		error!(
			Game,
			"failed to save game save to localStorage: {}",
			js_value_to_string(&e)
		);
	}
}

pub fn delete_game_save(name: &GameSaveName) {
	let local_storage = match get_local_storage() {
		Ok(local_storage) => local_storage,
		Err(e) => {
			error!(Game, "failed to get localStorage: {e}");
			return;
		}
	};

	let local_storage_item_key = get_local_storage_item_key_for_game_save_name(name);

	if let Err(e) = local_storage.remove_item(&local_storage_item_key) {
		error!(
			Game,
			"failed to remove game save {name} from localStorage: {}",
			js_value_to_string(&e)
		);
	}
}

fn get_local_storage() -> Result<web_sys::Storage, String> {
	web_sys::window()
		.expect("failed to get web window")
		.local_storage()
		.map_err(|e| js_value_to_string(&e))?
		.ok_or("no localStorage object found".to_string())
}

fn js_value_to_string(value: &wasm_bindgen::JsValue) -> String {
	value
		.as_string()
		.or_else(|| {
			js_sys::JSON::stringify(value)
				.ok()
				.and_then(|s| s.as_string())
		})
		.unwrap_or_else(|| "JavaScript error (unprintable value)".to_owned())
}
