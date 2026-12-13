//! Invite codes: the only way to open a company account (invite-only signup).
//!
//! Only a SHA-256 hash of each code is stored, like a password: whoever can read
//! the database still can't use the codes.

use anyhow::{ensure, Context, Result};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use uuid::Uuid;

/// A new random code, e.g. `inv_3f2a9c1e5b7d4e8a9c217d4e5f6a8b90` (122 random bits).
pub fn new_code() -> String {
    format!("inv_{}", Uuid::new_v4().simple())
}

/// The value stored in the database for a code. Surrounding whitespace is ignored,
/// so a code pasted with a trailing newline still matches.
pub fn hash_code(code: &str) -> String {
    hex::encode(Sha256::digest(code.trim().as_bytes()))
}

/// Creates an invite that opens a new company; whoever redeems it becomes its admin.
/// Returns the plain code. It is shown once and never stored.
pub async fn create_company_invite(
    db: &PgPool,
    company_name: &str,
    valid_days: i32,
) -> Result<String> {
    let company_name = company_name.trim();
    ensure!(
        !company_name.is_empty(),
        "the company name must not be empty"
    );
    ensure!(
        (1..=90).contains(&valid_days),
        "--days must be between 1 and 90"
    );

    let code = new_code();
    sqlx::query(
        "INSERT INTO org.invite_codes (code_hash, company_name, role, expires_at)
         VALUES ($1, $2, 'admin', now() + make_interval(days => $3))",
    )
    .bind(hash_code(&code))
    .bind(company_name)
    .bind(valid_days)
    .execute(db)
    .await
    .context("could not store the invite code")?;

    Ok(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_prefixed_and_unique() {
        let (a, b) = (new_code(), new_code());
        assert!(a.starts_with("inv_"));
        assert_eq!(a.len(), 36);
        assert_ne!(a, b);
    }

    #[test]
    fn hash_is_hex_sha256_and_ignores_surrounding_whitespace() {
        let hash = hash_code("inv_abc");
        assert_eq!(hash.len(), 64);
        assert_eq!(hash, hash_code("  inv_abc\n"));
        assert_ne!(hash, hash_code("inv_abd"));
    }
}
