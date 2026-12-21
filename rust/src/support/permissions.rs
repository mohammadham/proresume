//! Mirror of `App\Http\Helpers\UserPermissionHelper` for Rust handlers
//! (cron jobs, user panel, admin panel, and tenant microsites).
#![allow(dead_code)]

use laravel::db;
use serde::Serialize;

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct ActiveMembershipRow {
    pub id: i64,
    pub user_id: i64,
    pub package_id: i64,
    pub start_date: Option<String>,
    pub expire_date: Option<String>,
    pub status: i64,
}

#[derive(Debug, Clone, Serialize, db::FromRow)]
pub struct PackageRow {
    pub id: i64,
    pub title: Option<String>,
    pub features: Option<String>,
    pub term: Option<String>,
}

/// Active membership for `user_id` covering today's date (`status = 1`).
pub async fn user_package(user_id: i64) -> laravel::Result<Option<ActiveMembershipRow>> {
    db::query!(
        "SELECT id, user_id, package_id, CAST(start_date AS CHAR) AS start_date, CAST(expire_date AS CHAR) AS expire_date, status \
         FROM memberships \
         WHERE user_id = {user_id} AND status = 1 AND start_date <= CURDATE() AND expire_date >= CURDATE() \
         LIMIT 1"
    )
    .select_one_as::<ActiveMembershipRow>()
    .await
}

/// Feature list JSON array string for the user's active package.
pub async fn package_permissions(user_id: i64) -> laravel::Result<Vec<String>> {
    let Some(memb) = user_package(user_id).await? else {
        return Ok(Vec::new());
    };
    let pid = memb.package_id;
    let raw = db::query!("SELECT CAST(features AS CHAR) AS features FROM packages WHERE id = {pid} LIMIT 1")
        .scalar::<String>()
        .await?;
    Ok(parse_features(raw.as_deref()))
}

/// True if the user has a pending (`status = 0`, non-lifetime-placeholder) membership.
pub async fn has_pending_membership(user_id: i64) -> laravel::Result<bool> {
    let count = db::query!(
        "SELECT COUNT(*) FROM memberships WHERE user_id = {user_id} AND status = 0 AND YEAR(start_date) <> 9999"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    Ok(count > 0)
}

/// True if the user has a queued future membership (`start_date > CURDATE()`).
pub async fn has_next_membership(user_id: i64) -> laravel::Result<bool> {
    let count = db::query!(
        "SELECT COUNT(*) FROM memberships \
         WHERE user_id = {user_id} AND start_date > CURDATE() AND status <> 2 AND YEAR(start_date) <> 9999"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0);
    Ok(count > 0)
}

/// Parse a package's JSON `features` column into string feature keys.
pub fn parse_features(raw: Option<&str>) -> Vec<String> {
    let Some(text) = raw.filter(|s| !s.trim().is_empty()) else {
        return Vec::new();
    };
    serde_json::from_str::<Vec<serde_json::Value>>(text)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|v| v.as_str().map(|s| s.to_string()))
        .collect()
}

pub fn has_feature(features: &[String], feature: &str) -> bool {
    features.iter().any(|f| f == feature)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_features_handles_valid_empty_and_invalid_json() {
        let feats = parse_features(Some(r#"["Custom Domain","vCard","QR Builder"]"#));
        assert_eq!(feats.len(), 3);
        assert!(has_feature(&feats, "vCard"));
        assert!(!has_feature(&feats, "Appointment"));
        assert!(parse_features(None).is_empty());
        assert!(parse_features(Some("")).is_empty());
        assert!(parse_features(Some("not-json")).is_empty());
    }
}
