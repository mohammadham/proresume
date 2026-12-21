use laravel::config::database::Database;
use laravel::config::{self, Env};

#[config::section]
fn database(env: &Env) -> Database {
    let mut database = Database::from_env(env);
    // Match the PHP PDO session time zone (MariaDB SYSTEM), so TIMESTAMP columns
    // come back in the same local time Laravel formats.
    if let Some(connection) = database.connections.remove(&database.default.clone()) {
        database.connections.insert(
            database.default.clone(),
            connection.initialize("SET time_zone = 'SYSTEM'"),
        );
    }
    database
}
