//! Idempotent MariaDB startup schema migrations for ProResume Rust.
//!
//! Safely creates missing tables (`user_contact_messages`) and adds missing
//! columns (`appointment_bookings`, `categories`, `user_basic_settings`) using
//! MariaDB 10.6+ `IF NOT EXISTS` syntax so existing live data is never harmed.

use laravel::db;

pub async fn ensure_schema() -> laravel::Result<()> {
    db::query!(
        "CREATE TABLE IF NOT EXISTS user_contact_messages (
            id BIGINT UNSIGNED AUTO_INCREMENT PRIMARY KEY,
            user_id BIGINT UNSIGNED NOT NULL,
            fullname VARCHAR(255) NULL,
            email VARCHAR(255) NULL,
            subject VARCHAR(255) NULL,
            message TEXT NULL,
            created_at TIMESTAMP NULL,
            updated_at TIMESTAMP NULL,
            INDEX idx_ucm_user (user_id)
        ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci"
    )
    .statement()
    .await?;

    db::query!(
        "ALTER TABLE appointment_bookings
            ADD COLUMN IF NOT EXISTS phone VARCHAR(30) NULL,
            ADD COLUMN IF NOT EXISTS tracking_code VARCHAR(32) NULL,
            ADD COLUMN IF NOT EXISTS notes TEXT NULL,
            ADD COLUMN IF NOT EXISTS service_name VARCHAR(255) NULL,
            ADD COLUMN IF NOT EXISTS duration_minutes INT NOT NULL DEFAULT 30,
            ADD COLUMN IF NOT EXISTS cancel_reason VARCHAR(255) NULL"
    )
    .statement()
    .await?;

    db::query!(
        "ALTER TABLE categories
            ADD COLUMN IF NOT EXISTS duration_minutes INT NOT NULL DEFAULT 30,
            ADD COLUMN IF NOT EXISTS description TEXT NULL"
    )
    .statement()
    .await?;

    db::query!(
        "ALTER TABLE user_basic_settings
            ADD COLUMN IF NOT EXISTS appointment_enabled TINYINT NOT NULL DEFAULT 1,
            ADD COLUMN IF NOT EXISTS clinic_address VARCHAR(255) NULL,
            ADD COLUMN IF NOT EXISTS appointment_notes TEXT NULL,
            ADD COLUMN IF NOT EXISTS booking_window_days INT NOT NULL DEFAULT 30,
            ADD COLUMN IF NOT EXISTS default_slot_duration INT NOT NULL DEFAULT 30"
    )
    .statement()
    .await?;

    // --- PART 1 MIGRATIONS ---
    db::query!(
        "ALTER TABLE users
            ADD COLUMN IF NOT EXISTS verification_expires_at DATETIME NULL,
            ADD COLUMN IF NOT EXISTS locked_until DATETIME NULL"
    )
    .statement()
    .await?;

    db::query!(
        "ALTER TABLE memberships
            ADD COLUMN IF NOT EXISTS expiry_notified_at DATETIME NULL,
            ADD COLUMN IF NOT EXISTS reminder_notified_at DATETIME NULL"
    )
    .statement()
    .await?;

    Ok(())
}
