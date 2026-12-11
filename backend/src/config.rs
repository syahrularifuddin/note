use std::env;
use std::path::PathBuf;

use anyhow::bail;
use argon2::password_hash::PasswordHash;

/// Google sign-in. Any Google account may sign in; each gets its own notebook.
#[derive(Debug, Clone)]
pub struct GoogleConfig {
    pub client_id: String,
    pub client_secret: String,
}

#[derive(Debug, Clone)]
pub struct Config {
    /// argon2id PHC string from `note-backend hash-password`.
    pub password_hash: String,
    pub database_path: PathBuf,
    pub uploads_dir: PathBuf,
    pub port: u16,
    /// Off only for plain-http local runs; on in production.
    pub cookie_secure: bool,
    pub session_ttl_secs: i64,
    /// None hides Google sign-in; the password keeps working either way.
    pub google: Option<GoogleConfig>,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        // Real environment variables win; .env (mounted at /app/.env in Docker)
        // only fills the gaps. dotenvy reads the file literally, so the `$` in an
        // argon2 hash survives.
        dotenvy::dotenv().ok();

        let password_hash = env::var("NOTE_PASSWORD_HASH").unwrap_or_default();
        let password_hash = password_hash.trim().to_string();
        if password_hash.is_empty() {
            bail!(
                "NOTE_PASSWORD_HASH is not set. Refusing to start without a login \
                 (generate one with `note-backend hash-password`)."
            );
        }
        PasswordHash::new(&password_hash).map_err(|err| {
            anyhow::anyhow!("NOTE_PASSWORD_HASH is not a valid argon2 PHC hash: {err}")
        })?;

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
        let client_id = var("GOOGLE_CLIENT_ID");
        let google = if client_id.is_empty() {
            None
        } else {
            let client_secret = var("GOOGLE_CLIENT_SECRET");
            if client_secret.is_empty() {
                bail!("GOOGLE_CLIENT_ID is set, so GOOGLE_CLIENT_SECRET is required too.");
            }
            Some(GoogleConfig {
                client_id,
                client_secret,
            })
        };

        Ok(Self {
            password_hash,
            database_path,
            uploads_dir,
            port,
            cookie_secure,
            session_ttl_secs: 30 * 24 * 60 * 60,
            google,
        })
    }
}
