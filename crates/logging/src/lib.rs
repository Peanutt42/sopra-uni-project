#[cfg(not(target_arch = "wasm32"))]
use colored::{ColoredString, Colorize};

#[derive(Debug, Copy, Clone)]
pub enum LogTopic {
	General,
	Rendering,
	Audio,
	Networking,
	Scripting,
	Physics,
	UI,
	Game,
}
impl std::fmt::Display for LogTopic {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		write!(
			f,
			"{}",
			match self {
				LogTopic::General => "[GENERAL]   ",
				LogTopic::Rendering => "[RENDERING] ",
				LogTopic::Audio => "[AUDIO]     ",
				LogTopic::Networking => "[NETWORKING]",
				LogTopic::Scripting => "[SCRIPTING] ",
				LogTopic::Physics => "[PHYSICS]   ",
				LogTopic::UI => "[UI]        ",
				LogTopic::Game => "[GAME]      ",
			}
		)
	}
}

#[derive(Debug, Copy, Clone)]
pub enum LogVerbosity {
	Debug,
	Info,
	Warning,
	Error,
}
impl std::fmt::Display for LogVerbosity {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		write!(
			f,
			"{}",
			match self {
				LogVerbosity::Debug => "DEBUG",
				LogVerbosity::Info => "INFO ",
				LogVerbosity::Warning => "WARN ",
				LogVerbosity::Error => "ERROR",
			}
		)
	}
}
impl LogVerbosity {
	#[cfg(not(target_arch = "wasm32"))]
	pub fn colorize(self, msg: String) -> ColoredString {
		match self {
			LogVerbosity::Debug => msg.bright_black(),
			LogVerbosity::Info => msg.bright_white(),
			LogVerbosity::Warning => msg.yellow(),
			LogVerbosity::Error => msg.red(),
		}
	}
}

pub fn log(verbosity: LogVerbosity, topic: LogTopic, formatted: String) {
	#[cfg(target_arch = "wasm32")]
	{
		let console_msg = format!("{topic} {formatted}");

		match verbosity {
			LogVerbosity::Debug => web_sys::console::debug_1(&console_msg.into()),
			LogVerbosity::Info => web_sys::console::log_1(&console_msg.into()),
			LogVerbosity::Warning => web_sys::console::warn_1(&console_msg.into()),
			LogVerbosity::Error => web_sys::console::error_1(&console_msg.into()),
		}
	}

	#[cfg(not(target_arch = "wasm32"))]
	{
		println!(
			"{} {}",
			topic.to_string().bright_black(),
			verbosity.colorize(formatted)
		);
	}
}

#[macro_export]
macro_rules! debug {
	($topic:ident, $($arg:tt)*) => {{
		$crate::log($crate::LogVerbosity::Debug, $crate::LogTopic::$topic, format!($($arg)*));
	}};
}

#[macro_export]
macro_rules! info {
	($topic:ident, $($arg:tt)*) => {{
		$crate::log($crate::LogVerbosity::Info, $crate::LogTopic::$topic, format!($($arg)*));
	}};
}

#[macro_export]
macro_rules! warning {
	($topic:ident, $($arg:tt)*) => {{
		$crate::log($crate::LogVerbosity::Warning, $crate::LogTopic::$topic, format!($($arg)*));
	}};
}

#[macro_export]
macro_rules! error {
	($topic:ident, $($arg:tt)*) => {{
		$crate::log($crate::LogVerbosity::Error, $crate::LogTopic::$topic, format!($($arg)*));
	}};
}
