//! Verifies the access tokens Cognito issues after login.
//!
//! A token is accepted only if its signature matches one of the user pool's public
//! keys (JWKS), it is not expired, and it was issued by our user pool, as an access
//! token, for our app client. The keys are fetched once and refetched when a token
//! names a key we don't know yet (Cognito rotates keys).

use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use jsonwebtoken::{decode, decode_header, jwk::JwkSet, Algorithm, DecodingKey, Validation};
use serde::Deserialize;
use tokio::sync::RwLock;

/// Never fetch the keys more often than this, even for tokens with unknown key IDs.
const MIN_REFRESH_INTERVAL: Duration = Duration::from_secs(60);

#[derive(Debug, thiserror::Error)]
pub enum TokenError {
    #[error("invalid token")]
    Invalid,
    #[error("could not load the signing keys: {0}")]
    Keys(String),
}

/// The claims core-api uses from a Cognito access token.
#[derive(Debug, Deserialize)]
pub struct AccessClaims {
    /// The Cognito user ID; links to `org.recruiters.cognito_sub`.
    pub sub: String,
    token_use: String,
    client_id: String,
}

pub struct JwtVerifier {
    issuer: String,
    client_id: String,
    jwks_url: Option<String>,
    http: reqwest::Client,
    keys: RwLock<Keys>,
}

#[derive(Default)]
struct Keys {
    by_kid: HashMap<String, DecodingKey>,
    fetched_at: Option<Instant>,
}

impl JwtVerifier {
    /// For a Cognito user pool: keys come from `<issuer>/.well-known/jwks.json`.
    pub fn for_cognito(issuer: String, client_id: String) -> Self {
        let jwks_url = format!("{}/.well-known/jwks.json", issuer.trim_end_matches('/'));
        Self {
            issuer,
            client_id,
            jwks_url: Some(jwks_url),
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(5))
                .build()
                .expect("a valid HTTP client"),
            keys: RwLock::default(),
        }
    }

    /// With fixed keys and no fetching, for tests.
    pub fn with_keys(issuer: String, client_id: String, jwks: &JwkSet) -> Result<Self, TokenError> {
        let verifier = Self {
            issuer,
            client_id,
            jwks_url: None,
            http: reqwest::Client::new(),
            keys: RwLock::default(),
        };
        verifier.keys.try_write().expect("new lock").by_kid = parse_keys(jwks)?;
        Ok(verifier)
    }

    pub async fn verify(&self, token: &str) -> Result<AccessClaims, TokenError> {
        let header = decode_header(token).map_err(|_| TokenError::Invalid)?;
        let kid = header.kid.ok_or(TokenError::Invalid)?;
        let key = self.key(&kid).await?.ok_or(TokenError::Invalid)?;

        let mut validation = Validation::new(Algorithm::RS256);
        validation.set_issuer(&[&self.issuer]);
        validation.set_required_spec_claims(&["exp", "iss", "sub"]);
        // Cognito access tokens carry the app client in `client_id`, not in `aud`.
        validation.validate_aud = false;

        let claims = decode::<AccessClaims>(token, &key, &validation)
            .map_err(|_| TokenError::Invalid)?
            .claims;
        if claims.token_use != "access" || claims.client_id != self.client_id {
            return Err(TokenError::Invalid);
        }
        Ok(claims)
    }

    /// The key for `kid`, refetching the key set if it's unknown (at most once a minute).
    async fn key(&self, kid: &str) -> Result<Option<DecodingKey>, TokenError> {
        {
            let keys = self.keys.read().await;
            if let Some(key) = keys.by_kid.get(kid) {
                return Ok(Some(key.clone()));
            }
            let recently_fetched = keys
                .fetched_at
                .is_some_and(|at| at.elapsed() < MIN_REFRESH_INTERVAL);
            if self.jwks_url.is_none() || recently_fetched {
                return Ok(None);
            }
        }

        let mut keys = self.keys.write().await;
        let url = self.jwks_url.as_deref().expect("checked above");
        let jwks: JwkSet = self
            .http
            .get(url)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(|error| TokenError::Keys(error.to_string()))?
            .json()
            .await
            .map_err(|error| TokenError::Keys(error.to_string()))?;
        keys.by_kid = parse_keys(&jwks)?;
        keys.fetched_at = Some(Instant::now());
        tracing::info!(keys = keys.by_kid.len(), "loaded token signing keys");
        Ok(keys.by_kid.get(kid).cloned())
    }
}

fn parse_keys(jwks: &JwkSet) -> Result<HashMap<String, DecodingKey>, TokenError> {
    jwks.keys
        .iter()
        .filter_map(|jwk| jwk.common.key_id.clone().map(|kid| (kid, jwk)))
        .map(|(kid, jwk)| {
            DecodingKey::from_jwk(jwk)
                .map(|key| (kid, key))
                .map_err(|error| TokenError::Keys(error.to_string()))
        })
        .collect()
}
