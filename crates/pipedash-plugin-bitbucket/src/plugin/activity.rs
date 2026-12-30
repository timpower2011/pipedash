use std::collections::{
    BTreeMap,
    BTreeSet,
    HashMap,
};
use std::sync::{
    Mutex,
    MutexGuard,
    PoisonError,
};

use chrono::{
    DateTime,
    Duration,
    Utc,
};
use pipedash_plugin_api::{
    PipelineRun,
    PipelineStatus,
};

use crate::mapper;
use crate::types::{
    Pipeline,
    Repository,
};

const SETTLE: Duration = Duration::minutes(2);
const ACTIVE_FOR: Duration = Duration::days(1);
const RECHECK_ACTIVE: Duration = Duration::minutes(5);
const RECHECK_QUIET: Duration = Duration::hours(1);
const WALK_EVERY: Duration = Duration::hours(1);
const FOLLOW_WAITING_FOR: Duration = Duration::hours(1);

struct Check {
    at: DateTime<Utc>,
    runs: Vec<Pipeline>,
    listed: bool,
}

struct Tracked {
    repo: Repository,
    check: Option<Check>,
}

impl Tracked {
    fn due(&self, now: DateTime<Utc>) -> bool {
        let Some(check) = &self.check else {
            return true;
        };
        let pushed = self.repo.updated_on;
        if pushed.is_some_and(|pushed| check.at < pushed + SETTLE)
            || check.runs.iter().any(|run| in_flight(run, now))
        {
            return true;
        }
        let latest = check.runs.first().map(|run| run.created_on).max(pushed);
        let every = if latest.is_some_and(|latest| now - latest < ACTIVE_FOR) {
            RECHECK_ACTIVE
        } else {
            RECHECK_QUIET
        };
        now - check.at >= every
    }
}

fn in_flight(run: &Pipeline, now: DateTime<Utc>) -> bool {
    match mapper::map_status(&run.state) {
        PipelineStatus::Running => true,
        PipelineStatus::Pending | PipelineStatus::Halted => {
            now - run.created_on < FOLLOW_WAITING_FOR
        }
        _ => false,
    }
}

#[derive(Default)]
struct State {
    repos: BTreeMap<String, Tracked>,
    walked: Option<DateTime<Utc>>,
}

#[derive(Default)]
pub(super) struct Activity {
    state: Mutex<State>,
}

impl Activity {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn walk_due(&self, now: DateTime<Utc>) -> bool {
        self.state()
            .walked
            .is_none_or(|walked| now - walked >= WALK_EVERY)
    }

    pub(super) fn replace(&self, repos: Vec<Repository>, now: DateTime<Utc>) {
        let mut state = self.state();
        let mut known = std::mem::take(&mut state.repos);
        state.repos = repos
            .into_iter()
            .map(|repo| {
                let check = known.remove(&repo.full_name).and_then(|old| old.check);
                (repo.full_name.clone(), Tracked { repo, check })
            })
            .collect();
        state.walked = Some(now);
    }

    pub(super) fn follow(&self, repos: Vec<Repository>) {
        let mut state = self.state();
        for repo in repos {
            match state.repos.get_mut(&repo.full_name) {
                Some(tracked) => tracked.repo = repo,
                None => {
                    let tracked = Tracked { repo, check: None };
                    state.repos.insert(tracked.repo.full_name.clone(), tracked);
                }
            }
        }
    }

    pub(super) fn unknown<'a>(&self, names: &[&'a str]) -> Vec<&'a str> {
        let state = self.state();
        names
            .iter()
            .copied()
            .filter(|name| !state.repos.contains_key(*name))
            .collect()
    }

    pub(super) fn workspaces(&self) -> BTreeSet<String> {
        self.state()
            .repos
            .values()
            .map(|tracked| tracked.repo.workspace.slug.clone())
            .collect()
    }

    pub(super) fn due(&self, now: DateTime<Utc>) -> Vec<Repository> {
        self.state()
            .repos
            .values()
            .filter(|tracked| tracked.due(now))
            .map(|tracked| tracked.repo.clone())
            .collect()
    }

    pub(super) fn record(
        &self, full_name: &str, at: DateTime<Utc>, runs: Vec<Pipeline>, listed: bool,
    ) {
        if let Some(tracked) = self.state().repos.get_mut(full_name) {
            tracked.check = Some(Check { at, runs, listed });
        }
    }

    pub(super) fn check_soon(&self, full_name: &str) {
        if let Some(check) = self
            .state()
            .repos
            .get_mut(full_name)
            .and_then(|tracked| tracked.check.as_mut())
        {
            check.at = DateTime::UNIX_EPOCH;
        }
    }

    pub(super) fn pipelines(&self) -> Vec<pipedash_plugin_api::Pipeline> {
        self.state()
            .repos
            .values()
            .filter_map(|tracked| {
                let check = tracked.check.as_ref().filter(|check| check.listed)?;
                Some(mapper::map_pipeline(&tracked.repo, check.runs.first()))
            })
            .collect()
    }

    pub(super) fn recent_runs(
        &self, pipeline_ids: &[String], limit: usize,
    ) -> HashMap<String, Vec<PipelineRun>> {
        self.state()
            .repos
            .values()
            .filter_map(|tracked| {
                let repo = &tracked.repo;
                let id = mapper::pipeline_id(repo);
                let check = tracked.check.as_ref()?;
                pipeline_ids.contains(&id).then(|| {
                    let runs = check
                        .runs
                        .iter()
                        .take(limit)
                        .map(|run| mapper::map_pipeline_run(run, &repo.workspace.slug, &repo.slug))
                        .collect();
                    (id, runs)
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
