use std::cmp::Ordering;
use wraithpm_core::InstallPlan;

fn compare_plans(a: &InstallPlan, b: &InstallPlan) -> Ordering {
    b.score
        .cmp(&a.score)
        .then_with(|| a.candidate.provider_id.cmp(&b.candidate.provider_id))
        .then_with(|| a.candidate.name.cmp(&b.candidate.name))
}

/// Ranks candidate installation plans from highest score to lowest score,
/// breaking ties deterministically by provider identifier and package name.
pub fn rank_plans(mut plans: Vec<InstallPlan>) -> Vec<InstallPlan> {
    plans.sort_by(compare_plans);
    plans
}

/// Selects the top-ranked installation plan if any candidate is available.
pub fn best_plan(plans: Vec<InstallPlan>) -> Option<InstallPlan> {
    rank_plans(plans).into_iter().next()
}

#[cfg(test)]
mod tests {
    use super::*;
    use wraithpm_core::{ArtifactKind, PackageCandidate};

    fn sample_plan(provider_id: &str, score: i64) -> InstallPlan {
        InstallPlan {
            candidate: PackageCandidate {
                name: "ripgrep".to_string(),
                version: Some("14.1.0".to_string()),
                provider_id: provider_id.to_string(),
                artifact_kind: ArtifactKind::PrebuiltBinary,
                dependency_count: 0,
            },
            score,
            reason: "test candidate".to_string(),
            command_preview: format!("{provider_id} install ripgrep"),
        }
    }

    #[test]
    fn ranks_by_score_descending_and_breaks_ties_by_id() {
        let ranked = rank_plans(vec![
            sample_plan("npm", 500),
            sample_plan("brew", 990),
            sample_plan("cargo-binstall", 1000),
            sample_plan("uv", 500),
        ]);

        let order: Vec<(String, i64)> = ranked
            .into_iter()
            .map(|p| (p.candidate.provider_id, p.score))
            .collect();

        assert_eq!(
            order,
            vec![
                ("cargo-binstall".to_string(), 1000),
                ("brew".to_string(), 990),
                ("npm".to_string(), 500),
                ("uv".to_string(), 500),
            ]
        );
    }

    #[test]
    fn best_plan_returns_none_on_empty_input() {
        assert!(best_plan(Vec::new()).is_none());
    }
}
