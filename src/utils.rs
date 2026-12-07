use std::sync::Mutex;
use sqlx::{ Row, sqlite };
use serde::{ Serialize, Deserialize };

// user profiles table row
#[derive(Debug, Serialize, Deserialize)]
pub struct User {
	pub user_id: String,
	pub time: String,
	pub name: String,
	pub email: String,
}

impl User{
	pub fn from_row(row: sqlite::SqliteRow) -> User {
		User {
			user_id: row.try_get("user_id").unwrap_or("___".to_string()),
			time: row.try_get("time").unwrap_or("___".to_string()),
			name: row.try_get("name").unwrap_or("___".to_string()),
			email: row.try_get("email").unwrap_or("___".to_string())
		}
	}
}

// cleanliness score report table row
#[derive(Debug, Serialize, Deserialize)]
pub struct ScoreReport {
	pub sink_dishes: i32,
	pub sink_debris: i32,
	pub floor_debris: i32,
	pub counter_debris: i32,
	pub score: i32,
	pub date: String,
	pub pass: bool
}

impl ScoreReport{
	pub fn from_row(row: sqlite::SqliteRow) -> ScoreReport {
		ScoreReport {
			sink_dishes: row.try_get("sink_dishes").unwrap_or(0),
			sink_debris: row.try_get("sink_debris").unwrap_or(0),
			floor_debris: row.try_get("floor_debris").unwrap_or(0),
			counter_debris: row.try_get("counter_debris").unwrap_or(0),
			score: row.try_get("score").unwrap_or(0),
			date: row.try_get("date").unwrap_or("___".to_string()),
			pass: row.try_get("pass").unwrap_or(false)
		}
	}
}


// user profile utility structs
#[derive(Debug, Deserialize)]
pub struct UpdateUser {
	pub user_id: String,
	pub time: String,
	pub name: String,
	pub email: String
}

#[derive(Debug, Deserialize)]
pub struct NewUser {
	pub time: String,
	pub name: String,
	pub email: String
}

#[derive(Debug, Deserialize)]
pub struct GetScoreReport {
	pub sink_dishes: i32,
	pub sink_debris: i32,
	pub floor_debris: i32,
	pub counter_debris: i32,
	pub score: i32  // between 0-1000
}

#[derive(Debug, Deserialize, Clone)]
pub struct GlobalSettings {
	pub threshold: i32, // between 0-1000
	pub delay: i32,
	pub time: String
}

impl GlobalSettings {
	pub fn default() -> GlobalSettings {
		GlobalSettings { threshold: 400, time: "18:00".to_string(), delay: 5 }
	}
	
	pub fn new(threshold: i32, time: String, delay: i32) -> GlobalSettings {
		GlobalSettings { threshold, delay, time }
	}
}

pub struct Appdata {
	pub db_pool: sqlite::SqlitePool,
	pub settings: Mutex<GlobalSettings>
}
