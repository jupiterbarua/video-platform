//! The identity provider: where recruiters' logins live (Cognito).
//!
//! core-api talks to it through the `IdentityProvider` trait, so tests use a fake
//! and a laptop without Cognito still starts (signup then answers 503).

use async_trait::async_trait;
use aws_sdk_cognitoidentityprovider::{
    operation::admin_create_user::AdminCreateUserError,
    types::{AttributeType, DeliveryMediumType},
    Client,
};
use uuid::Uuid;

#[derive(Debug, thiserror::Error)]
pub enum IdpError {
    #[error("a login with this email already exists")]
    UserExists,
    #[error("signup is not configured (no Cognito user pool)")]
    NotConfigured,
    #[error("identity provider error: {0}")]
    Other(String),
}

#[async_trait]
pub trait IdentityProvider: Send + Sync {
    /// Creates a login and emails the user a temporary password.
    /// Returns the user's permanent ID (Cognito `sub`).
    async fn create_user(&self, email: &str, company_id: Uuid) -> Result<String, IdpError>;
}

/// The real one: AWS Cognito, credentials from the environment (instance role on the host).
pub struct CognitoIdp {
    client: Client,
    user_pool_id: String,
}

impl CognitoIdp {
    pub async fn new(user_pool_id: String) -> Self {
        let config = aws_config::load_from_env().await;
        Self {
            client: Client::new(&config),
            user_pool_id,
        }
    }
}

#[async_trait]
impl IdentityProvider for CognitoIdp {
    async fn create_user(&self, email: &str, company_id: Uuid) -> Result<String, IdpError> {
        let attribute = |name: &str, value: String| {
            AttributeType::builder()
                .name(name)
                .value(value)
                .build()
                .map_err(|error| IdpError::Other(error.to_string()))
        };

        let output = self
            .client
            .admin_create_user()
            .user_pool_id(&self.user_pool_id)
            .username(email)
            .user_attributes(attribute("email", email.to_string())?)
            .user_attributes(attribute("email_verified", "true".to_string())?)
            .user_attributes(attribute("custom:company_id", company_id.to_string())?)
            .desired_delivery_mediums(DeliveryMediumType::Email)
            .send()
            .await
            .map_err(|error| match error.into_service_error() {
                AdminCreateUserError::UsernameExistsException(_) => IdpError::UserExists,
                other => IdpError::Other(other.to_string()),
            })?;

        output
            .user()
            .and_then(|user| user.attributes().iter().find(|a| a.name() == "sub"))
            .and_then(|sub| sub.value())
            .map(str::to_string)
            .ok_or_else(|| IdpError::Other("Cognito returned no sub".to_string()))
    }
}

/// Used when no user pool is configured, e.g. on a laptop.
pub struct DisabledIdp;

#[async_trait]
impl IdentityProvider for DisabledIdp {
    async fn create_user(&self, _email: &str, _company_id: Uuid) -> Result<String, IdpError> {
        Err(IdpError::NotConfigured)
    }
}
