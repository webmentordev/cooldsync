use std::{
    collections::HashSet,
    net::IpAddr,
    sync::{Arc, RwLock},
};

use sqlx::SqlitePool;

const BAIT_PREFIXES: [&str; 6] = [".env", ".git", ".aws", "wp-", "wordpress", "php"];
const BAIT_SUFFIXES: [&str; 2] = [".env", ".php"];

#[derive(Clone)]
pub struct AutoBan {
    trusted: Arc<RwLock<HashSet<IpAddr>>>,
}

impl AutoBan {
    pub async fn start(pool: &SqlitePool) -> anyhow::Result<Self> {
        sqlx::query("CREATE TABLE IF NOT EXISTS trusted_ips (ip TEXT PRIMARY KEY NOT NULL)")
            .execute(pool)
            .await?;
        sqlx::query(
            "INSERT OR IGNORE INTO trusted_ips (ip)
             SELECT DISTINCT ip FROM http_logs WHERE username IS NOT NULL",
        )
        .execute(pool)
        .await?;

        let stored: Vec<String> = sqlx::query_scalar("SELECT ip FROM trusted_ips")
            .fetch_all(pool)
            .await?;

        Ok(Self {
            trusted: Arc::new(RwLock::new(
                stored.iter().filter_map(|ip| ip.parse().ok()).collect(),
            )),
        })
    }

    pub fn should_block(&self, ip: IpAddr, path: &str) -> bool {
        is_bait(path) && !is_local(ip) && !self.trusted.read().unwrap().contains(&ip)
    }

    pub async fn trust(&self, pool: &SqlitePool, ip: IpAddr) {
        if self.trusted.read().unwrap().contains(&ip) {
            return;
        }

        let saved = sqlx::query("INSERT OR IGNORE INTO trusted_ips (ip) VALUES (?)")
            .bind(ip.to_string())
            .execute(pool)
            .await;

        match saved {
            Ok(_) => {
                self.trusted.write().unwrap().insert(ip);
            }
            Err(e) => eprintln!("trusted ip error: {e}"),
        }
    }
}

fn is_bait(path: &str) -> bool {
    urlencoding::decode(path)
        .unwrap_or_else(|_| path.into())
        .to_ascii_lowercase()
        .split('/')
        .any(|segment| {
            BAIT_PREFIXES.iter().any(|p| segment.starts_with(p))
                || BAIT_SUFFIXES.iter().any(|s| segment.ends_with(s))
        })
}

fn is_local(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_loopback() || v4.is_private() || v4.is_link_local(),
        IpAddr::V6(v6) => v6.is_loopback() || v6.is_unique_local() || v6.is_unicast_link_local(),
    }
}
