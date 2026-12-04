use game::{
	BoardSize, Config, ConfigValidationError, LightningEventConfig, LoadConfigError, ShipType,
	WSServerConfig,
};
use std::collections::HashMap;

#[test]
fn test_valid_configuration() {
	let config = Config::load_from_json(include_str!("valid_configuration.json")).unwrap();

	assert_eq!(
		config,
		Config {
			server: WSServerConfig { url: None },
			board: BoardSize::new(10, 5),
			ship_amounts: [
				(ShipType::Explorer, 2),
				(ShipType::Cruiser, 3),
				(ShipType::Mothership, 4)
			]
			.into_iter()
			.collect::<HashMap<_, _>>(),
			lightning_event: LightningEventConfig {
				enabled: false,
				start_round: 0,
			}
		}
	);
}

#[test]
fn test_load_configuration_from_invalid_json() {
	// inlined json as string so that the invalid json file is not shown as error in editor
	let error = Config::load_from_json(
		r#"{
  "server": {
    "url": null
  },
  "board": {
    "x": 10,
    "y": 5
  },
  "ships": [
    {
      "type": "EXPLORER",
      "amount": 2
    },
    {
      "type": "CRUISER",
      "amount": 3
    },
    {
      "type": "MOTHERSHIP",
      "amount": 4
    }
  ],
  "lightningEvent": {
    "enabled": false,
    "startRound": 0
  },
  "trailing_comma": true,
}"#,
	)
	.unwrap_err();

	match error {
		LoadConfigError::ParseJSON(json_error) => {
			assert!(json_error.is_syntax());
		}
		_ => panic!("different error: {error}"),
	}
}

#[test]
fn test_load_configuration_with_missing_field() {
	let error =
		Config::load_from_json(include_str!("missing_field_configuration.json")).unwrap_err();

	match error {
		LoadConfigError::ParseJSON(json_error) => {
			assert!(json_error.is_data());
		}
		_ => panic!("different error: {error}"),
	}
}

#[test]
fn test_load_impossible_configuration() {
	let error = Config::load_from_json(include_str!("impossible_configuration.json")).unwrap_err();

	assert!(matches!(
		error,
		LoadConfigError::Validation(ConfigValidationError::ShipDoesNotFit {
			cell_count: 3,
			board_size: BoardSize { x: 2, y: 2 },
		})
	));
}

/// 5x2 board with one 4 length ship and two ships length 3 (mothership).
/// the width and total cell count checks both dont find any problem
/// (1*4 + 2*3 = 10 = 5*2 and 3 < 4 < 5), but this is a edge case with no possible valid placement!
#[test]
fn test_load_seemingly_possible_impossible_configuration() {
	let error = Config::load_from_json(include_str!(
		"seemingly_possible_but_impossible_configuration.json"
	))
	.unwrap_err();

	let LoadConfigError::Validation(validation_error) = error else {
		panic!("should be a validation error, but is {error}");
	};

	assert_eq!(
		validation_error,
		ConfigValidationError::NoPossibleShipPlacement
	);
}
