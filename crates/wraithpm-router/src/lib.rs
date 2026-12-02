use std::cmp::Reverse;

use wraithpm_core::{ArtifactKind, InstallPlan, PackageCandidate};

const PREBUILT_BASE_SCORE: i64 = 1000;
const SCRIPT_BASE_SCORE: i64 = 500;
const SOURCE_BASE_SCORE: i64 = 100;
const UNKNOWN_BASE_SCORE: i64 = 0;
const DEPENDENCY_PENALTY_PER_DEP: i64 = 10;

/// Scores a candidate installation option, prioritizing artifact kind first and penalizing
/// heavy dependency counts second.
///
/// Rather than chasing the fastest mirror alone, routing optimizes end-to-end install time:
/// a prebuilt binary that downloads a bit slower is still far faster than building from source.
pub fn score(c: &PackageCandidate) -> i64 {
    let base: i64 = match c.artifact {
        ArtifactKind::PrebuiltBinary => PREBUILT_BASE_SCORE,
        ArtifactKind::ScriptInstall => SCRIPT_BASE_SCORE,
        ArtifactKind::SourceBuild => SOURCE_BASE_SCORE,
        ArtifactKind::Unknown => UNKNOWN_BASE_SCORE,
    };

    let penalty = i64::from(c.dependency_count).saturating_mul(DEPENDENCY_PENALTY_PER_DEP);
    base.saturating_sub(penalty)
}

/// Returns installation plans sorted in descending order of candidate score.
pub fn rank(mut plans: Vec<InstallPlan>) -> Vec<InstallPlan> {
    plans.sort_by_key(|p| Reverse(score(&p.candidate)));
    plans
}

/// Selects the highest-scoring installation plan, if any are provided.
pub fn select_best(plans: Vec<InstallPlan>) -> Option<InstallPlan> {
    rank(plans).into_iter().next()
}
