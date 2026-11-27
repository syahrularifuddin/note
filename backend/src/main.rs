use std::io::{BufRead, IsTerminal, Write};

use anyhow::Context;
use note_backend::config::Config;
use note_backend::{app, build_state, hash_password};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    match std::env::args().nth(1).as_deref() {
        Some("hash-password") => {
            hash_password_cli()?;
            return Ok(());
        }
        Some("backup") => {
            backup_cli().await?;
            return Ok(());
        }
        _ => {}
    }

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "note_backend=info,tower_http=info".into()),
        )
        .init();

    let config = Config::from_env()?;
    let port = config.port;
    let state = build_state(config).await?;
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port))
        .await
        .with_context(|| format!("could not bind port {port}"))?;
    tracing::info!("note-api listening on :{port}");
    axum::serve(listener, app(state))
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

fn hash_password_cli() -> anyhow::Result<()> {
    let stdin = std::io::stdin();
    if stdin.is_terminal() {
        eprint!("Password: ");
        std::io::stderr().flush().ok();
    }
    let mut line = String::new();
    stdin.lock().read_line(&mut line)?;
    // Keep spaces that are part of the password; drop only the line ending.
    let password = line.trim_end_matches(['\r', '\n']);
    if password.is_empty() {
        anyhow::bail!("empty password; nothing hashed");
    }
    println!("{}", hash_password(password)?);
    Ok(())
}

async fn backup_cli() -> anyhow::Result<()> {
    let destination = std::env::args()
        .nth(2)
        .context("usage: note-backend backup <destination.db>")?;
    let destination = std::path::PathBuf::from(destination);
    if destination.exists() {
        anyhow::bail!(
            "{} already exists; choose a new filename so a backup is never overwritten",
            destination.display()
        );
    }
    dotenvy::dotenv().ok();
    let data_dir = std::env::var("NOTE_DATA_DIR").unwrap_or_else(|_| "data".into());
    let database = std::path::Path::new(&data_dir).join("note.db");

    let pool = note_backend::db::connect(&database).await?;
    // VACUUM INTO is SQLite's online backup: it writes a consistent snapshot of
    // a live WAL database, unlike copying note.db by hand.
    sqlx::query("VACUUM INTO ?")
        .bind(destination.to_string_lossy().to_string())
        .execute(&pool)
        .await?;
    pool.close().await;
    println!(
        "backup written to {} ({})",
        destination.display(),
        std::fs::metadata(&destination)?.len()
    );
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c().await.ok();
    };
    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut signal) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            signal.recv().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}
