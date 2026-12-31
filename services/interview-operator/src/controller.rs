//! The reconcile loop: read the InterviewProcessing and its current Job, ask the
//! pipeline what to do, do it, write the status. Runs again whenever the resource
//! or one of its Jobs changes.

use std::{sync::Arc, time::Duration};

use futures::StreamExt;
use k8s_openapi::api::batch::v1::{Job, JobSpec};
use k8s_openapi::api::core::v1::{
    Capabilities, Container, EnvVar, PodSecurityContext, PodSpec, PodTemplateSpec,
    ResourceRequirements, SeccompProfile, SecurityContext,
};
use k8s_openapi::apimachinery::pkg::api::resource::Quantity;
use kube::api::{Api, ObjectMeta, Patch, PatchParams, PostParams};
use kube::runtime::controller::{Action, Controller};
use kube::runtime::finalizer::{finalizer, Event};
use kube::runtime::watcher;
use kube::{Client, Resource, ResourceExt};
use serde_json::json;
use tracing::{info, warn};

use crate::crd::{InterviewProcessing, InterviewProcessingStatus, Phase};
use crate::pipeline::{decide, Decision, JobState};

/// Added to every InterviewProcessing; removed after cleanup on delete.
pub const FINALIZER: &str = "video-platform.io/cleanup";
const FIELD_MANAGER: &str = "interview-operator";

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Kubernetes API: {0}")]
    Kube(#[from] kube::Error),
    #[error("finalizer: {0}")]
    Finalizer(#[source] Box<kube::runtime::finalizer::Error<Error>>),
    #[error("resource has no namespace")]
    NoNamespace,
}

pub struct Context {
    pub client: Client,
}

/// Watch InterviewProcessings (and the Jobs they own) in one namespace.
pub async fn run(client: Client, namespace: &str) {
    let resources: Api<InterviewProcessing> = Api::namespaced(client.clone(), namespace);
    let jobs: Api<Job> = Api::namespaced(client.clone(), namespace);
    let ctx = Arc::new(Context { client });

    info!(namespace, "watching InterviewProcessing resources");
    Controller::new(resources, watcher::Config::default())
        // A change to a Job we own (e.g. it finished) triggers the owner's reconcile.
        .owns(jobs, watcher::Config::default())
        .shutdown_on_signal()
        .run(reconcile, error_policy, ctx)
        .for_each(|result| async move {
            match result {
                Ok((obj, _)) => info!(name = %obj.name, "reconciled"),
                Err(e) => warn!(error = %e, "reconcile failed"),
            }
        })
        .await;
}

async fn reconcile(ip: Arc<InterviewProcessing>, ctx: Arc<Context>) -> Result<Action, Error> {
    let ns = ip.namespace().ok_or(Error::NoNamespace)?;
    let api: Api<InterviewProcessing> = Api::namespaced(ctx.client.clone(), &ns);

    // The finalizer helper adds our finalizer first, then calls Apply on every
    // change, and Cleanup once when the resource is being deleted.
    finalizer(&api, FINALIZER, ip, |event| async {
        match event {
            Event::Apply(ip) => apply(ip, &ctx, &ns).await,
            Event::Cleanup(ip) => cleanup(ip).await,
        }
    })
    .await
    .map_err(|e| Error::Finalizer(Box::new(e)))
}

async fn apply(ip: Arc<InterviewProcessing>, ctx: &Context, ns: &str) -> Result<Action, Error> {
    let name = ip.name_any();
    let status = ip.status.clone().unwrap_or_default();
    let jobs: Api<Job> = Api::namespaced(ctx.client.clone(), ns);

    let job_state = match crate::pipeline::current_step(&status) {
        Some(step) => job_state(jobs.get_opt(&job_name(&name, step)).await?.as_ref()),
        None => JobState::Missing,
    };

    match decide(&status, job_state) {
        Decision::StartStep(step) => {
            let job = build_job(&ip, step)?;
            match jobs.create(&PostParams::default(), &job).await {
                Ok(_) => info!(%name, step, "created job"),
                // Already there (we were faster than the cache): fine, idempotent.
                Err(kube::Error::Api(e)) if e.code == 409 => {}
                Err(e) => return Err(e.into()),
            }
            let new = InterviewProcessingStatus {
                phase: Phase::Running,
                current_step: Some(step.to_string()),
                message: None,
                ..status
            };
            patch_status(ctx, ns, &name, &new).await?;
            Ok(Action::await_change())
        }
        Decision::Wait => Ok(Action::requeue(Duration::from_secs(60))),
        Decision::Complete { step, next } => {
            let mut completed = status.completed_steps.clone();
            if !completed.iter().any(|s| s == step) {
                completed.push(step.to_string());
            }
            let new = InterviewProcessingStatus {
                phase: if next.is_some() {
                    Phase::Running
                } else {
                    Phase::Succeeded
                },
                current_step: next.map(str::to_string),
                completed_steps: completed,
                message: next.is_none().then(|| "all steps completed".to_string()),
            };
            patch_status(ctx, ns, &name, &new).await?;
            info!(%name, step, next = next.unwrap_or("-"), "step completed");
            // The status change triggers the next reconcile, which starts `next`.
            Ok(Action::await_change())
        }
        Decision::Fail { step } => {
            let new = InterviewProcessingStatus {
                phase: Phase::Failed,
                current_step: Some(step.to_string()),
                message: Some(format!(
                    "step {step} failed; see: kubectl logs job/{}",
                    job_name(&name, step)
                )),
                ..status
            };
            patch_status(ctx, ns, &name, &new).await?;
            warn!(%name, step, "step failed");
            Ok(Action::await_change())
        }
        Decision::Finished => Ok(Action::await_change()),
    }
}

/// Runs once when the resource is deleted, before Kubernetes removes it. The Jobs
/// go away on their own (owner references); this is where external cleanup
/// belongs, e.g. deleting the interview's temporary files in S3.
async fn cleanup(ip: Arc<InterviewProcessing>) -> Result<Action, Error> {
    info!(name = %ip.name_any(), interview = %ip.spec.interview_id, "cleanup done");
    Ok(Action::await_change())
}

fn error_policy(_ip: Arc<InterviewProcessing>, error: &Error, _ctx: Arc<Context>) -> Action {
    warn!(%error, "will retry in 30 s");
    Action::requeue(Duration::from_secs(30))
}

pub fn job_name(resource: &str, step: &str) -> String {
    format!("{resource}-{step}")
}

/// A Job is done when it has a Complete or Failed condition that is True.
pub fn job_state(job: Option<&Job>) -> JobState {
    let Some(job) = job else {
        return JobState::Missing;
    };
    let conditions = job.status.as_ref().and_then(|s| s.conditions.as_ref());
    let is = |t: &str| {
        conditions.is_some_and(|cs| cs.iter().any(|c| c.type_ == t && c.status == "True"))
    };
    if is("Complete") {
        JobState::Succeeded
    } else if is("Failed") {
        JobState::Failed
    } else {
        JobState::Running
    }
}

/// The Job for one step: owned by the InterviewProcessing, so deleting the
/// resource deletes its Jobs (garbage collection).
pub fn build_job(ip: &InterviewProcessing, step: &str) -> Result<Job, Error> {
    let owner = ip.controller_owner_ref(&()).ok_or(Error::NoNamespace)?;
    let name = job_name(&ip.name_any(), step);
    Ok(Job {
        metadata: ObjectMeta {
            name: Some(name),
            owner_references: Some(vec![owner]),
            labels: Some(
                [
                    (
                        "app.kubernetes.io/managed-by".to_string(),
                        FIELD_MANAGER.to_string(),
                    ),
                    (
                        "video-platform.io/interview".to_string(),
                        ip.spec.interview_id.clone(),
                    ),
                    ("video-platform.io/step".to_string(), step.to_string()),
                ]
                .into(),
            ),
            ..Default::default()
        },
        spec: Some(JobSpec {
            backoff_limit: Some(1),
            ttl_seconds_after_finished: Some(3600),
            template: PodTemplateSpec {
                metadata: None,
                spec: Some(PodSpec {
                    restart_policy: Some("Never".to_string()),
                    security_context: Some(PodSecurityContext {
                        run_as_non_root: Some(true),
                        run_as_user: Some(65534),
                        seccomp_profile: Some(SeccompProfile {
                            type_: "RuntimeDefault".to_string(),
                            ..Default::default()
                        }),
                        ..Default::default()
                    }),
                    containers: vec![Container {
                        name: step.to_string(),
                        image: Some(ip.spec.worker_image.clone()),
                        // Placeholder work. The interview id comes in as an environment
                        // variable, never pasted into the command line.
                        command: Some(vec![
                            "sh".into(),
                            "-c".into(),
                            format!("echo \"{step}: interview $INTERVIEW_ID\"; sleep 5"),
                        ]),
                        env: Some(vec![EnvVar {
                            name: "INTERVIEW_ID".into(),
                            value: Some(ip.spec.interview_id.clone()),
                            ..Default::default()
                        }]),
                        resources: Some(ResourceRequirements {
                            requests: Some(
                                [
                                    ("cpu".to_string(), Quantity("10m".into())),
                                    ("memory".to_string(), Quantity("16Mi".into())),
                                ]
                                .into(),
                            ),
                            limits: Some([("memory".to_string(), Quantity("64Mi".into()))].into()),
                            ..Default::default()
                        }),
                        security_context: Some(SecurityContext {
                            allow_privilege_escalation: Some(false),
                            read_only_root_filesystem: Some(true),
                            capabilities: Some(Capabilities {
                                drop: Some(vec!["ALL".into()]),
                                ..Default::default()
                            }),
                            ..Default::default()
                        }),
                        ..Default::default()
                    }],
                    ..Default::default()
                }),
            },
            ..Default::default()
        }),
        ..Default::default()
    })
}

async fn patch_status(
    ctx: &Context,
    ns: &str,
    name: &str,
    status: &InterviewProcessingStatus,
) -> Result<(), Error> {
    let api: Api<InterviewProcessing> = Api::namespaced(ctx.client.clone(), ns);
    let patch = json!({ "status": status });
    api.patch_status(name, &PatchParams::default(), &Patch::Merge(&patch))
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crd::InterviewProcessingSpec;
    use k8s_openapi::api::batch::v1::{JobCondition, JobStatus};

    fn resource() -> InterviewProcessing {
        let mut ip = InterviewProcessing::new(
            "interview-42",
            InterviewProcessingSpec {
                interview_id: "42".into(),
                worker_image: "busybox:1.37".into(),
            },
        );
        ip.metadata.namespace = Some("proxima".into());
        ip.metadata.uid = Some("1234-uid".into());
        ip
    }

    fn job_with(condition: &str) -> Job {
        Job {
            status: Some(JobStatus {
                conditions: Some(vec![JobCondition {
                    type_: condition.into(),
                    status: "True".into(),
                    ..Default::default()
                }]),
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    #[test]
    fn job_state_reads_conditions() {
        assert_eq!(job_state(None), JobState::Missing);
        assert_eq!(job_state(Some(&Job::default())), JobState::Running);
        assert_eq!(job_state(Some(&job_with("Complete"))), JobState::Succeeded);
        assert_eq!(job_state(Some(&job_with("Failed"))), JobState::Failed);
    }

    #[test]
    fn job_is_owned_named_and_safe() {
        let job = build_job(&resource(), "transcode").unwrap();
        assert_eq!(job.metadata.name.as_deref(), Some("interview-42-transcode"));
        let owner = &job.metadata.owner_references.as_ref().unwrap()[0];
        assert_eq!(owner.kind, "InterviewProcessing");
        assert_eq!(owner.controller, Some(true));
        let pod = job.spec.unwrap().template.spec.unwrap();
        assert_eq!(pod.security_context.unwrap().run_as_non_root, Some(true));
        let c = &pod.containers[0];
        assert!(
            !c.command.as_ref().unwrap()[2].contains("42"),
            "interview id must not be in the command"
        );
        assert_eq!(c.env.as_ref().unwrap()[0].value.as_deref(), Some("42"));
    }
}
