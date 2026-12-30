use std::collections::HashMap;

use chrono::{
    DateTime,
    Utc,
};
use pipedash_plugin_api::config::selected_items;
use pipedash_plugin_api::support::join_buffered;
use pipedash_plugin_api::utils::collect_partial;
use pipedash_plugin_api::*;

use super::BitbucketPlugin;
use crate::{
    config,
    types,
};

const CONCURRENT_CHECKS: usize = 8;
const RECENT_RUNS: usize = 50;

impl BitbucketPlugin {
    pub(super) async fn fetch_pipelines_impl(&self) -> PluginResult<Vec<Pipeline>> {
        let now = Utc::now();
        match selected_items(&self.config) {
            Some(selected) if !config::follow_all(&self.config) => {
                self.list_selected(&selected).await?;
            }
            _ => self.list_all(now).await?,
        }

        let due = self.activity.due(now);
        let checks: Vec<_> = due.iter().map(|repo| self.check(repo, now)).collect();
        usable(join_buffered(checks, CONCURRENT_CHECKS).await)?;

        Ok(self.activity.pipelines())
    }

    pub(super) async fn fetch_recent_runs_impl(
        &self, pipeline_ids: &[String], limit: usize,
    ) -> PluginResult<HashMap<String, Vec<PipelineRun>>> {
        Ok(self.activity.recent_runs(pipeline_ids, limit))
    }

    async fn list_selected(&self, selected: &[String]) -> PluginResult<()> {
        let client = self.client()?;
        let names: Vec<&str> = selected.iter().map(String::as_str).collect();
        let unknown = self.activity.unknown(&names);

        if unknown.len() < names.len() {
            let workspaces = self.activity.workspaces();
            let listings: Vec<_> = workspaces
                .iter()
                .map(|workspace| client.recently_updated_repositories(workspace, false))
                .collect();
            let updated = usable(join_buffered(listings, CONCURRENT_CHECKS).await)?
                .into_iter()
                .flatten()
                .filter(|repo| selected.contains(&repo.full_name))
                .collect();
            self.activity.follow(updated);
        }

        let requests: Vec<_> = unknown
            .iter()
            .map(|full_name| client.get_repository(full_name))
            .collect();
        let found = usable(join_buffered(requests, CONCURRENT_CHECKS).await)?;
        self.activity.follow(found);
        Ok(())
    }

    async fn list_all(&self, now: DateTime<Utc>) -> PluginResult<()> {
        let client = self.client()?;
        if self.activity.walk_due(now) {
            let everything = PaginationParams {
                page: 1,
                page_size: usize::MAX,
            };
            let repos = client.list_all_repositories(&everything).await?.items;
            self.activity.replace(repos, now);
            return Ok(());
        }

        for workspace in self.activity.workspaces() {
            let updated = client
                .recently_updated_repositories(&workspace, true)
                .await?;
            self.activity.follow(updated);
        }
        Ok(())
    }

    async fn check(&self, repo: &types::Repository, now: DateTime<Utc>) -> PluginResult<()> {
        let client = self.client()?;
        let (workspace, slug) = (&repo.workspace.slug, &repo.slug);
        let runs = match client.list_pipelines(workspace, slug, RECENT_RUNS).await {
            Ok(runs) => runs,
            Err(error) => {
                if !error.is_transient() && !is_denied(&error) {
                    self.activity
                        .record(&repo.full_name, now, Vec::new(), false);
                }
                return Err(error);
            }
        };
        let listed = !runs.is_empty()
            || (!config::follow_all(&self.config)
                && client
                    .has_pipelines_file(workspace, slug)
                    .await
                    .unwrap_or(true));
        self.activity.record(&repo.full_name, now, runs, listed);
        Ok(())
    }
}

fn is_denied(error: &PluginError) -> bool {
    matches!(error, PluginError::AuthenticationFailed(_))
}

fn usable<T>(mut results: Vec<PluginResult<T>>) -> PluginResult<Vec<T>> {
    let denied = results
        .iter()
        .position(|result| result.as_ref().is_err_and(is_denied));
    if let Some(denied) = denied {
        return results.swap_remove(denied).map(|_| Vec::new());
    }
    collect_partial(
        results,
        |error| tracing::warn!(%error, item = "repository", "Skipping failed Bitbucket item"),
    )
}

#[cfg(test)]
mod tests;
