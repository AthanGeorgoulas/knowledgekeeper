use parking_lot::{Mutex, RwLock};
use rusqlite::Connection;

pub struct AppState {
    pub db: Mutex<Connection>,
    pub ollama_model: RwLock<String>,
}

impl AppState {
    pub fn new(conn: Connection, model: String) -> Self {
        Self {
            db: Mutex::new(conn),
            ollama_model: RwLock::new(model),
        }
    }
}
