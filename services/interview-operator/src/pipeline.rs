use crate::crd::{InterviewProcessingStatus, Phase};

pub const STEPS: [&str; 4] = ["validate", "transcode", "transcribe", "merge"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JobState {
    Missing,
    Running,
    Succeeded,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decision {
    /// Create the Job for this step (and mark the resource Running).
    StartStep(&'static str),
    /// The Job is still running: wait for its next change.
    Wait,
    /// The step finished: record it; `next` is None when the pipeline is done.
    Complete {
        step: &'static str,
        next: Option<&'static str>,
    },
    /// The step's Job failed: stop the pipeline.
    Fail { step: &'static str },
    /// Succeeded or Failed already: nothing more to do.
    Finished,
}

/// The first step that hasn't completed, or None when all have.
pub fn current_step(status: &InterviewProcessingStatus) -> Option<&'static str> {
    STEPS
        .iter()
        .copied()
        .find(|s| !status.completed_steps.iter().any(|c| c == s))
}

pub fn decide(status: &InterviewProcessingStatus, job: JobState) -> Decision {
    if matches!(status.phase, Phase::Succeeded | Phase::Failed) {
        return Decision::Finished;
    }
    let Some(step) = current_step(status) else {
        // All steps recorded but phase not yet Succeeded: finish it.
        return Decision::Complete {
            step: STEPS[STEPS.len() - 1],
            next: None,
        };
    };
    match job {
        JobState::Missing => Decision::StartStep(step),
        JobState::Running => Decision::Wait,
        JobState::Failed => Decision::Fail { step },
        JobState::Succeeded => {
            let next = STEPS.iter().copied().skip_while(|s| *s != step).nth(1);
            Decision::Complete { step, next }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status(phase: Phase, done: &[&str]) -> InterviewProcessingStatus {
        InterviewProcessingStatus {
            phase,
            completed_steps: done.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn new_resource_starts_the_first_step() {
        assert_eq!(
            decide(&status(Phase::Pending, &[]), JobState::Missing),
            Decision::StartStep("validate")
        );
    }

    #[test]
    fn running_job_means_wait() {
        assert_eq!(
            decide(&status(Phase::Running, &[]), JobState::Running),
            Decision::Wait
        );
    }

    #[test]
    fn finished_step_moves_to_the_next() {
        assert_eq!(
            decide(&status(Phase::Running, &["validate"]), JobState::Succeeded),
            Decision::Complete {
                step: "transcode",
                next: Some("transcribe")
            }
        );
    }

    #[test]
    fn last_step_finishes_the_pipeline() {
        assert_eq!(
            decide(
                &status(Phase::Running, &["validate", "transcode", "transcribe"]),
                JobState::Succeeded
            ),
            Decision::Complete {
                step: "merge",
                next: None
            }
        );
    }

    #[test]
    fn failed_job_fails_the_pipeline() {
        assert_eq!(
            decide(&status(Phase::Running, &["validate"]), JobState::Failed),
            Decision::Fail { step: "transcode" }
        );
    }

    #[test]
    fn terminal_phases_do_nothing() {
        assert_eq!(
            decide(&status(Phase::Succeeded, &STEPS), JobState::Missing),
            Decision::Finished
        );
        assert_eq!(
            decide(&status(Phase::Failed, &["validate"]), JobState::Missing),
            Decision::Finished
        );
    }

    #[test]
    fn deciding_twice_gives_the_same_answer() {
        // Level-triggered: reconcile may run any number of times for the same state.
        let s = status(Phase::Running, &["validate"]);
        assert_eq!(decide(&s, JobState::Missing), decide(&s, JobState::Missing));
    }
}
