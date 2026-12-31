//! The custom resource: one InterviewProcessing per submitted interview.
//!
//! ```yaml
//! apiVersion: video-platform.io/v1alpha1
//! kind: InterviewProcessing
//! metadata:
//!   name: interview-42
//! spec:
//!   interviewId: "42"
//!

use kube::CustomResource;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// What the user asks for: process this interview.

#[derive(CustomResource, Deserialize, Serialize, Clone, Debug, PartialEq, JsonSchema)]
#[kube(
    group = "video-platform.io",
    version = "v1alpha1",
    kind = "InterviewProcessing",
    namespaced,
    status = "InterviewProcessingStatus",
    shortname = "ip",
    printcolumn = r#"{"name":"Interview","type":"string","jsonPath":".spec.interviewId"}"#,
    printcolumn = r#"{"name":"Phase","type":"string","jsonPath":".status.phase"}"#,
    printcolumn = r#"{"name":"Step","type":"string","jsonPath":".status.currentStep"}"#,
    printcolumn = r#"{"name":"Age","type":"date","jsonPath":".metadata.creationTimestamp"}"#
)]
#[serde(rename_all = "camelCase")]
pub struct InterviewProcessingSpec {
    /// The interview to process. Lowercase letters, digits and dashes only:
    /// it ends up in Job names and environment variables.
    #[schemars(
        length(min = 1, max = 40),
        regex(pattern = r"^[a-z0-9]([a-z0-9-]*[a-z0-9])?$")
    )]
    pub interview_id: String,

    /// Container image for the pipeline steps. Placeholder workers for now.
    #[serde(default = "default_worker_image")]
    pub worker_image: String,
}

pub fn default_worker_image() -> String {
    "busybox:1.37".to_string()
}

/// What the operator reports back.
#[derive(Deserialize, Serialize, Clone, Debug, Default, PartialEq, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct InterviewProcessingStatus {
    /// Pending, Running, Succeeded or Failed.
    #[serde(default)]
    pub phase: Phase,
    /// The step whose Job is running, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_step: Option<String>,
    /// Steps that finished successfully, in order.
    #[serde(default)]
    pub completed_steps: Vec<String>,
    /// Human-readable detail, e.g. why it failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

#[derive(Deserialize, Serialize, Clone, Copy, Debug, Default, PartialEq, Eq, JsonSchema)]
pub enum Phase {
    #[default]
    Pending,
    Running,
    Succeeded,
    Failed,
}

#[cfg(test)]
mod tests {
    use super::*;
    use kube::CustomResourceExt;

    #[test]
    fn crd_has_expected_names_and_validation() {
        let crd = InterviewProcessing::crd();
        assert_eq!(
            crd.metadata.name.as_deref(),
            Some("interviewprocessings.video-platform.io")
        );
        let yaml = serde_yaml::to_string(&crd).unwrap();
        assert!(
            yaml.contains("pattern: ^[a-z0-9]([a-z0-9-]*[a-z0-9])?$"),
            "{yaml}"
        );
        assert!(yaml.contains("maxLength: 40"));
        assert!(
            yaml.contains("subresources:"),
            "status must be a subresource"
        );
    }

    #[test]
    fn worker_image_defaults_when_missing() {
        let spec: InterviewProcessingSpec =
            serde_json::from_str(r#"{"interviewId":"42"}"#).unwrap();
        assert_eq!(spec.worker_image, "busybox:1.37");
    }
}
