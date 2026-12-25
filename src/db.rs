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
        "CREATE TABLE IF NOT EXISTS settings (
            key   TEXT PRIMARY KEY NOT NULL,
            value TEXT NOT NULL
        )",
    ];

    for sql in statements {
        sqlx::query(sql).execute(&mut *tx).await?;
    }

    migrate_super_admin(&mut tx).await?;

    migrate_storage(&mut tx).await?;

    tx.commit().await?;
    Ok(())
}

async fn migrate_storage(conn: &mut sqlx::SqliteConnection) -> Result<()> {
    let exists: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM pragma_table_info('files') WHERE name = 'storage'",
    )
    .fetch_one(&mut *conn)
    .await?;

    if exists == 0 {
        sqlx::query(
            "ALTER TABLE files ADD COLUMN storage TEXT NOT NULL DEFAULT 'local'
             CHECK (storage IN ('local', 's3'))",
        )
        .execute(&mut *conn)
        .await?;
    }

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
        "INSERT INTO users (id, email, username, password_hash, role, is_super_admin)
         VALUES (?, ?, ?, ?, 'admin', 1)",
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

pub async fn set_password(pool: &SqlitePool, email: &str, password: &str) -> Result<()> {
    if password.len() < 8 {
        return Err(anyhow!("password must be at least 8 characters"));
    }

    let email = email.trim().to_lowercase();

    let salt = SaltString::generate(&mut OsRng);
    let password_hash = Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map_err(|e| anyhow!("failed to hash password: {e}"))?
        .to_string();

    let result = sqlx::query("UPDATE users SET password_hash = ? WHERE email = ?")
        .bind(&password_hash)
        .bind(&email)
        .execute(pool)
        .await?;

    if result.rows_affected() == 0 {
        return Err(anyhow!("no user found with email {email}"));
    }

    if email == "admin@admin.com" {
        tokio::fs::write(
            "auth.txt",
            format!("email: {email}\nusername: admin\npassword: {password}\n"),
        )
        .await?;
    }

    Ok(())
}

pub async fn set_email(pool: &SqlitePool, old_email: &str, new_email: &str) -> Result<()> {
    let old_email = old_email.trim().to_lowercase();
    let new_email = new_email.trim().to_lowercase();

    if !new_email.contains('@') {
        return Err(anyhow!("invalid email"));
    }

    let result = sqlx::query("UPDATE users SET email = ? WHERE email = ?")
        .bind(&new_email)
        .bind(&old_email)
        .execute(pool)
        .await
        .map_err(|e| match e {
            sqlx::Error::Database(ref db) if db.is_unique_violation() => {
                anyhow!("email {new_email} is already in use")
            }
            other => other.into(),
        })?;

    if result.rows_affected() == 0 {
        return Err(anyhow!("no user found with email {old_email}"));
    }

    if old_email == "admin@admin.com" {
        if let Ok(contents) = tokio::fs::read_to_string("auth.txt").await {
            let updated: Vec<String> = contents
                .lines()
                .map(|line| {
                    if line.starts_with("email:") {
                        format!("email: {new_email}")
                    } else {
                        line.to_string()
                    }
                })
                .collect();
            tokio::fs::write("auth.txt", updated.join("\n") + "\n").await?;
        }
    }

    Ok(())
}

async fn migrate_super_admin(conn: &mut sqlx::SqliteConnection) -> Result<()> {
    let exists: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM pragma_table_info('users') WHERE name = 'is_super_admin'",
    )
    .fetch_one(&mut *conn)
    .await?;

    if exists == 0 {
        sqlx::query(
            "ALTER TABLE users ADD COLUMN is_super_admin INTEGER NOT NULL DEFAULT 0
             CHECK (is_super_admin IN (0, 1))",
        )
        .execute(&mut *conn)
        .await?;
    }

    let statements = [
        "UPDATE users SET is_super_admin = 1, role = 'admin'
         WHERE id = (SELECT id FROM users ORDER BY created_at, id LIMIT 1)
           AND NOT EXISTS (SELECT 1 FROM users WHERE is_super_admin = 1)",
        "CREATE UNIQUE INDEX IF NOT EXISTS users_one_super_admin
         ON users (is_super_admin) WHERE is_super_admin = 1",
        "CREATE TRIGGER IF NOT EXISTS users_protect_super_admin
         BEFORE UPDATE OF role, is_super_admin ON users
         FOR EACH ROW
         WHEN OLD.is_super_admin = 1 AND (NEW.role <> 'admin' OR NEW.is_super_admin <> 1)
         BEGIN
             SELECT RAISE(ABORT, 'super admin cannot be changed');
         END",
        "CREATE TRIGGER IF NOT EXISTS users_prevent_super_admin_delete
         BEFORE DELETE ON users
         FOR EACH ROW
         WHEN OLD.is_super_admin = 1
         BEGIN
             SELECT RAISE(ABORT, 'super admin cannot be deleted');
         END",
    ];

    for sql in statements {
        sqlx::query(sql).execute(&mut *conn).await?;
    }

    Ok(())
}

pub async fn set_role(pool: &SqlitePool, email: &str, role: &str) -> Result<()> {
    let email = email.trim().to_lowercase();

    let is_super_admin: Option<bool> =
        sqlx::query_scalar("SELECT is_super_admin FROM users WHERE email = ?")
            .bind(&email)
            .fetch_optional(pool)
            .await?;

    match is_super_admin {
        None => return Err(anyhow!("no user found with email {email}")),
        Some(true) => return Err(anyhow!("the super admin cannot be changed")),
        Some(false) => {}
    }

    sqlx::query("UPDATE users SET role = ? WHERE email = ?")
        .bind(role)
        .bind(&email)
        .execute(pool)
        .await?;

    Ok(())
}
