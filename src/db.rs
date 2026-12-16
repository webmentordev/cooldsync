use anyhow::{Result, anyhow};
use argon2::{
    Argon2,
    password_hash::{PasswordHasher, SaltString, rand_core::OsRng},
};
use rand::{Rng, distributions::Alphanumeric};
use sqlx::SqlitePool;
use uuid::Uuid;

pub async fn init(pool: &SqlitePool) -> Result<()> {
    let mut tx = pool.begin().await?;

    let statements = [
        "CREATE TABLE IF NOT EXISTS users (
            id            TEXT PRIMARY KEY NOT NULL,
            email         TEXT NOT NULL UNIQUE,
            username      TEXT NOT NULL UNIQUE,
            password_hash TEXT NOT NULL,
            role          TEXT NOT NULL DEFAULT 'user' CHECK (role IN ('admin', 'user')),
            created_at    TEXT NOT NULL DEFAULT (datetime('now')),
            updated_at    TEXT NOT NULL DEFAULT (datetime('now'))
        )",
        "CREATE TRIGGER IF NOT EXISTS users_set_updated_at
         AFTER UPDATE ON users
         FOR EACH ROW
         WHEN NEW.updated_at = OLD.updated_at
         BEGIN
             UPDATE users SET updated_at = datetime('now') WHERE id = NEW.id;
         END",
        "CREATE TABLE IF NOT EXISTS folders (
            id         TEXT PRIMARY KEY NOT NULL,
            owner_id   TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            parent_id  TEXT REFERENCES folders(id) ON DELETE CASCADE,
            name       TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            updated_at TEXT NOT NULL DEFAULT (datetime('now'))
        )",
        "CREATE UNIQUE INDEX IF NOT EXISTS folders_unique_name
         ON folders (owner_id, COALESCE(parent_id, ''), name)",
        "CREATE INDEX IF NOT EXISTS folders_parent ON folders (parent_id)",
        "CREATE TABLE IF NOT EXISTS files (
            id         TEXT PRIMARY KEY NOT NULL,
            owner_id   TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            folder_id  TEXT REFERENCES folders(id) ON DELETE CASCADE,
            name       TEXT NOT NULL,
            size       INTEGER NOT NULL,
            mime       TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            updated_at TEXT NOT NULL DEFAULT (datetime('now'))
        )",
        "CREATE UNIQUE INDEX IF NOT EXISTS files_unique_name
         ON files (owner_id, COALESCE(folder_id, ''), name)",
        "CREATE INDEX IF NOT EXISTS files_folder ON files (folder_id)",
        "CREATE TABLE IF NOT EXISTS folder_shares (
            folder_id  TEXT NOT NULL REFERENCES folders(id) ON DELETE CASCADE,
            user_id    TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            PRIMARY KEY (folder_id, user_id)
        )",
        "CREATE TABLE IF NOT EXISTS file_shares (
            file_id    TEXT NOT NULL REFERENCES files(id) ON DELETE CASCADE,
            user_id    TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            PRIMARY KEY (file_id, user_id)
        )",
        "CREATE TABLE IF NOT EXISTS api_tokens (
            id            TEXT PRIMARY KEY NOT NULL,
            owner_id      TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
            name          TEXT NOT NULL,
            token_hash    TEXT NOT NULL UNIQUE,
            token_prefix  TEXT NOT NULL,
            created_at    TEXT NOT NULL DEFAULT (datetime('now')),
            last_used_at  TEXT
        )",
        "CREATE TABLE IF NOT EXISTS activity_logs (
            id         INTEGER PRIMARY KEY AUTOINCREMENT,
            user_id    TEXT,
            username   TEXT NOT NULL,
            action     TEXT NOT NULL,
            target     TEXT,
            detail     TEXT,
            created_at TEXT NOT NULL DEFAULT (datetime('now'))
        )",
        "CREATE INDEX IF NOT EXISTS activity_action ON activity_logs (action)",
    ];

    for sql in statements {
        sqlx::query(sql).execute(&mut *tx).await?;
    }

    tx.commit().await?;
    Ok(())
}

pub async fn seed_admin(pool: &SqlitePool) -> Result<()> {
    let mut tx = pool.begin().await?;

    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users")
        .fetch_one(&mut *tx)
        .await?;

    if count > 0 {
        return Ok(());
    }

    let password: String = rand::thread_rng()
        .sample_iter(&Alphanumeric)
        .take(24)
        .map(char::from)
        .collect();

    let salt = SaltString::generate(&mut OsRng);
    let password_hash = Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map_err(|e| anyhow!("failed to hash password: {e}"))?
        .to_string();

    sqlx::query(
        "
    INSERT INTO users (id, email, username, password_hash, role) VALUES (?, ?, ?, ?, 'admin')",
    )
    .bind(Uuid::now_v7().to_string())
    .bind("admin@admin.com")
    .bind("admin")
    .bind(&password_hash)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    println!("==================================================");
    println!(" Admin account created");
    println!("   email:    admin@admin.com");
    println!("   username: admin");
    println!("   password: {password}");
    println!(" Save this now. It will not be shown again. Saved in the auth.txt file");
    println!("==================================================");

    tokio::fs::write(
        "auth.txt",
        format!("email: admin@admin.com\nusername: admin\npassword: {password}\n"),
    )
    .await?;

    Ok(())
}
