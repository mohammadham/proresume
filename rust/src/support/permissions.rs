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

pub const UNLIMITED_QUOTA: i64 = 999_999;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LimitResource {
    Vcards,
    Blogs,
    BlogCategories,
    Services,
    Skills,
    Portfolios,
    PortfolioCategories,
    Languages,
    JobExperiences,
    Educations,
}

impl LimitResource {
    pub fn label(self) -> &'static str {
        match self {
            Self::Vcards => "vCards",
            Self::Blogs => "Blogs",
            Self::BlogCategories => "Blog Categories",
            Self::Services => "Services",
            Self::Skills => "Skills",
            Self::Portfolios => "Portfolios",
            Self::PortfolioCategories => "Portfolio Categories",
            Self::Languages => "Languages",
            Self::JobExperiences => "Job Experiences",
            Self::Educations => "Educations",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct LimitStatus {
    pub current: i64,
    pub limit: i64,
    pub unlimited: bool,
}

#[derive(Debug, Clone, db::FromRow)]
struct PackageQuotaRow {
    number_of_vcards: Option<i64>,
    number_of_blogs: Option<i64>,
    number_of_blog_categories: Option<i64>,
    number_of_services: Option<i64>,
    number_of_skills: Option<i64>,
    number_of_portfolios: Option<i64>,
    number_of_portfolio_categories: Option<i64>,
    number_of_languages: Option<i64>,
    number_of_job_expriences: Option<i64>,
    number_of_education: Option<i64>,
}

/// Pure quota evaluator (`999999` -> `unlimited: true`, `<= 0` / `None` -> blocked,
/// `current >= limit` -> blocked with `current/limit`).
pub fn evaluate_limit(current: i64, limit: Option<i64>, label: &str) -> Result<LimitStatus, String> {
    match limit {
        None | Some(..=0) => Err(format!(
            "Your current package does not include {}. Please upgrade your package.",
            label
        )),
        Some(lim) if lim >= UNLIMITED_QUOTA => Ok(LimitStatus {
            current,
            limit: lim,
            unlimited: true,
        }),
        Some(lim) if current >= lim => Err(format!(
            "{} limit reached ({}/{}). Please upgrade your package.",
            label, current, lim
        )),
        Some(lim) => Ok(LimitStatus {
            current,
            limit: lim,
            unlimited: false,
        }),
    }
}

/// Returns active membership ID for `user_id` if `status = 1` and covering today.
pub async fn active_membership_id(user_id: i64) -> Option<i64> {
    user_package(user_id).await.ok().flatten().map(|m| m.id)
}

/// Verifies `user_id` holds an active non-expired membership whose package enables `feature`.
pub async fn require_user_feature(user_id: i64, feature: &str) -> Result<(), String> {
    let Some(memb) = user_package(user_id).await.map_err(|e| e.to_string())? else {
        return Err(
            "Your membership has expired or is inactive. Please renew or extend your package."
                .to_string(),
        );
    };
    let pid = memb.package_id;
    let raw = db::query!("SELECT CAST(features AS CHAR) AS features FROM packages WHERE id = {pid} LIMIT 1")
        .scalar::<String>()
        .await
        .map_err(|e| e.to_string())?;
    let feats = parse_features(raw.as_deref());
    if has_feature(&feats, feature) {
        Ok(())
    } else {
        Err(format!(
            "Your current package does not include the '{}' feature. Please upgrade your package.",
            feature
        ))
    }
}

/// Checks active membership and package numeric quota for `resource`.
pub async fn check_package_limit(
    user_id: i64,
    resource: LimitResource,
) -> Result<LimitStatus, String> {
    let Some(memb) = user_package(user_id).await.map_err(|e| e.to_string())? else {
        return Err(
            "Your membership has expired or is inactive. Please renew or extend your package."
                .to_string(),
        );
    };
    let pid = memb.package_id;
    let quota = db::query!(
        "SELECT number_of_vcards, number_of_blogs, number_of_blog_categories, number_of_services, \
                number_of_skills, number_of_portfolios, number_of_portfolio_categories, \
                number_of_languages, number_of_job_expriences, number_of_education \
         FROM packages WHERE id = {pid} LIMIT 1"
    )
    .select_one_as::<PackageQuotaRow>()
    .await
    .map_err(|e| e.to_string())?
    .ok_or_else(|| "Active package record not found.".to_string())?;

    let limit = match resource {
        LimitResource::Vcards => quota.number_of_vcards,
        LimitResource::Blogs => quota.number_of_blogs,
        LimitResource::BlogCategories => quota.number_of_blog_categories,
        LimitResource::Services => quota.number_of_services,
        LimitResource::Skills => quota.number_of_skills,
        LimitResource::Portfolios => quota.number_of_portfolios,
        LimitResource::PortfolioCategories => quota.number_of_portfolio_categories,
        LimitResource::Languages => quota.number_of_languages,
        LimitResource::JobExperiences => quota.number_of_job_expriences,
        LimitResource::Educations => quota.number_of_education,
    };

    let current = match resource {
        LimitResource::Vcards => {
            db::query!("SELECT COUNT(*) FROM user_vcards WHERE user_id = {user_id}")
                .scalar::<i64>()
                .await
        }
        LimitResource::Blogs => {
            db::query!("SELECT COUNT(*) FROM user_blogs WHERE user_id = {user_id}")
                .scalar::<i64>()
                .await
        }
        LimitResource::BlogCategories => {
            db::query!("SELECT COUNT(*) FROM user_blog_categories WHERE user_id = {user_id}")
                .scalar::<i64>()
                .await
        }
        LimitResource::Services => {
            db::query!("SELECT COUNT(*) FROM user_services WHERE user_id = {user_id}")
                .scalar::<i64>()
                .await
        }
        LimitResource::Skills => {
            db::query!("SELECT COUNT(*) FROM user_skills WHERE user_id = {user_id}")
                .scalar::<i64>()
                .await
        }
        LimitResource::Portfolios => {
            db::query!("SELECT COUNT(*) FROM user_portfolios WHERE user_id = {user_id}")
                .scalar::<i64>()
                .await
        }
        LimitResource::PortfolioCategories => {
            db::query!("SELECT COUNT(*) FROM user_portfolio_categories WHERE user_id = {user_id}")
                .scalar::<i64>()
                .await
        }
        LimitResource::Languages => {
            db::query!("SELECT COUNT(*) FROM user_languages WHERE user_id = {user_id}")
                .scalar::<i64>()
                .await
        }
        LimitResource::JobExperiences => {
            db::query!("SELECT COUNT(*) FROM job_experiences WHERE user_id = {user_id}")
                .scalar::<i64>()
                .await
        }
        LimitResource::Educations => {
            db::query!("SELECT COUNT(*) FROM user_educations WHERE user_id = {user_id}")
                .scalar::<i64>()
                .await
        }
    }
    .map_err(|e| e.to_string())?
    .unwrap_or(0);

    evaluate_limit(current, limit, resource.label())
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

    #[test]
    fn evaluate_limit_enforces_unlimited_zero_and_boundaries() {
        let unl = evaluate_limit(500, Some(999_999), "Skills").unwrap();
        assert!(unl.unlimited);
        assert_eq!(unl.current, 500);
        assert_eq!(unl.limit, 999_999);

        let ok = evaluate_limit(4, Some(5), "Portfolios").unwrap();
        assert!(!ok.unlimited);
        assert_eq!(ok.current, 4);
        assert_eq!(ok.limit, 5);

        let at_cap = evaluate_limit(5, Some(5), "Portfolios").unwrap_err();
        assert!(at_cap.contains("5/5"));

        let over_cap = evaluate_limit(7, Some(5), "Portfolios").unwrap_err();
        assert!(over_cap.contains("7/5"));

        assert!(evaluate_limit(0, Some(0), "vCards").is_err());
        assert!(evaluate_limit(0, Some(-1), "vCards").is_err());
        assert!(evaluate_limit(0, None, "vCards").is_err());
    }
}
