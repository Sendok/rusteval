mod http;
mod judge;

pub use http::{HttpTarget, TargetError, TargetFailure, TargetOutput, TargetRequest};
pub(crate) use http::{MAX_RESPONSE_BYTES, is_public};
pub use judge::{JudgeClient, JudgeDecision, JudgeError};

use rusteval_domain::Observation;

/// Fixture latency is synthetic and deterministic, independent of wall-clock load.
pub fn fixture(output: &str) -> Observation {
    Observation::fixture(output)
}
