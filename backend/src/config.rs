use std::env;
use std::path::PathBuf;

use anyhow::bail;

/// Google sign-in. Any Google account may sign in; each gets its own notebook.
#[derive(Debug, Clone)]
pub struct GoogleConfig {
    pub client_id: String,
    pub client_secret: String,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub database_path: PathBuf,
    pub uploads_dir: PathBuf,
    pub port: u16,
    /// Off only for plain-http local runs; on in production.
    pub cookie_secure: bool,
    pub session_ttl_secs: i64,
    /// The only way in.
    pub google: GoogleConfig,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        // Real environment variables win; .env (mounted at /app/.env in Docker)
        // only fills the gaps.
        dotenvy::dotenv().ok();

        let data_dir = PathBuf::from(env::var("NOTE_DATA_DIR").unwrap_or_else(|_| "data".into()));
        let database_path = data_dir.join("note.db");
        let uploads_dir = data_dir.join("uploads");

        let port = env::var("NOTE_PORT")
            .or_else(|_| env::var("PORT"))
            .ok()
            .and_then(|p| p.parse().ok())
            .unwrap_or(8080);

        let cookie_secure = match env::var("NOTE_COOKIE_SECURE") {
            Ok(v) => !matches!(v.trim().to_ascii_lowercase().as_str(), "false" | "0" | "no"),
            Err(_) => true,
        };

        let var = |key: &str| env::var(key).unwrap_or_default().trim().to_string();
        let google = GoogleConfig {
            client_id: var("GOOGLE_CLIENT_ID"),
            client_secret: var("GOOGLE_CLIENT_SECRET"),
        };
        if google.client_id.is_empty() || google.client_secret.is_empty() {
            bail!(
                "GOOGLE_CLIENT_ID and GOOGLE_CLIENT_SECRET are not set. Refusing to start \
                 without a login: Google sign-in is the only one."
            );
        }

        Ok(Self {
            database_path,
            uploads_dir,
            port,
            cookie_secure,
            session_ttl_secs: 30 * 24 * 60 * 60,
            google,
        })
    }
}
