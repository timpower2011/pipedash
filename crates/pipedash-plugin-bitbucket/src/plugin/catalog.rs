use std::collections::HashMap;
use std::sync::Arc;

use pipedash_plugin_api::config::selected_items;
use pipedash_plugin_api::support::join_buffered;
use pipedash_plugin_api::utils::collect_partial;
use pipedash_plugin_api::*;

use super::BitbucketPlugin;
use crate::client::BitbucketClient;
use crate::{
    mapper,
    types,
};

impl BitbucketPlugin {
    pub(super) async fn fetch_all_repositories(&self) -> PluginResult<Vec<types::Repository>> {
        let client = self.client()?;
        let mut all_repos = Vec::new();
        let mut page = 1;

        const MAX_PAGES: usize = 50;

        loop {
            let params = PaginationParams {
                page,
                page_size: 100,
            };
            let response = client.list_all_repositories(&params).await?;

            if response.items.is_empty() {
                break;
            }

            all_repos.extend(response.items);

            if !response.has_more || page >= MAX_PAGES {
                break;
            }
            page += 1;
        }

        if let Some(selected) = selected_items(&self.config) {
            Ok(all_repos
                .into_iter()
                .filter(|r| selected.contains(&r.full_name))
                .collect())
        } else {
            Ok(all_repos)
        }
    }

    pub(super) async fn fetch_organizations_impl(&self) -> PluginResult<Vec<Organization>> {
        let client = self.client()?;
        let workspaces = client.list_workspaces().await?;

        Ok(workspaces
            .into_iter()
            .map(|w| Organization {
                id: w.uuid,
                name: if w.name.is_empty() {
                    w.slug.clone()
                } else {
                    w.name
                },
                description: Some(w.slug),
            })
            .collect())
    }

    pub(super) async fn ids_with_ci_impl(&self, ids: Vec<String>) -> PluginResult<Vec<String>> {
        let client = self.client()?;
        let repos: HashMap<String, (String, String)> = self
            .fetch_all_repositories()
            .await?
            .into_iter()
            .map(|repo| (repo.full_name, (repo.workspace.slug, repo.slug)))
            .collect();
        Ok(retain_with_ci(ids, |id| {
            let repo = repos.get(&id).cloned();
            async move {
                let Some((workspace, slug)) = repo else {
                    return Ok(true);
                };
                if !client
                    .list_pipelines(&workspace, &slug, 1)
                    .await?
                    .is_empty()
                {
                    return Ok(true);
                }
                client.has_pipelines_file(&workspace, &slug).await
            }
        })
        .await)
    }

    pub(super) async fn fetch_available_pipelines_impl(
        &self, params: Option<PaginationParams>,
    ) -> PluginResult<PaginatedResponse<AvailablePipeline>> {
        let client = self.client()?;
        let params = params.unwrap_or_default();

        let response = client.list_all_repositories(&params).await?;

        let available = response
            .items
            .iter()
            .map(mapper::map_available_pipeline)
            .collect();

        Ok(PaginatedResponse::new(
            available,
            response.page,
            response.page_size,
            response.total_count,
        ))
    }

    pub(super) async fn fetch_available_pipelines_filtered_impl(
        &self, org: Option<String>, search: Option<String>, params: Option<PaginationParams>,
    ) -> PluginResult<PaginatedResponse<AvailablePipeline>> {
        let client = self.client()?;
        let params = params.unwrap_or_default();

        let Some(search_term) = search else {
            let response = if let Some(workspace) = &org {
                client.list_repositories(workspace, &params).await?
            } else {
                client.list_all_repositories(&params).await?
            };
            let available = response
                .items
                .iter()
                .map(mapper::map_available_pipeline)
                .collect();
            return Ok(PaginatedResponse::new(
                available,
                params.page,
                params.page_size,
                response.total_count,
            ));
        };

        let search_lower = search_term.to_lowercase();
        let scope = org.as_deref().unwrap_or_default();
        let repos = match self.repo_cache.get(scope) {
            Some(repos) => repos,
            None => {
                let walked = Arc::new(search_scope(client, org.as_deref()).await?);
                self.repo_cache.put(scope, walked.clone());
                walked
            }
        };
        let matches: Vec<AvailablePipeline> = repos
            .iter()
            .map(mapper::map_available_pipeline)
            .filter(|p| {
                p.name.to_lowercase().contains(&search_lower)
                    || p.id.to_lowercase().contains(&search_lower)
            })
            .collect();

        let total_count = matches.len();
        let start = params
            .page
            .saturating_sub(1)
            .saturating_mul(params.page_size);
        let items: Vec<AvailablePipeline> = matches
            .into_iter()
            .skip(start)
            .take(params.page_size)
            .collect();
        let mut response =
            PaginatedResponse::new(items, params.page, params.page_size, total_count);
        response.has_more = start.saturating_add(response.items.len()) < total_count;
        Ok(response)
    }

    pub(super) async fn fetch_pipelines_impl(&self) -> PluginResult<Vec<Pipeline>> {
        let mut results: Vec<_> = match selected_items(&self.config) {
            Some(mut selected) => {
                selected.sort_unstable();
                selected.dedup();
                let requests: Vec<_> = selected
                    .iter()
                    .map(|full_name| self.selected_pipeline(full_name))
                    .collect();
                join_buffered(requests, 8).await
            }
            None => {
                let repos = self.fetch_all_repositories().await?;
                let requests: Vec<_> = repos
                    .iter()
                    .map(|repo| self.repository_pipeline(repo))
                    .collect();
                join_buffered(requests, 8).await
            }
        };

        if let Some(denied) = results
            .iter()
            .position(|result| matches!(result, Err(PluginError::AuthenticationFailed(_))))
        {
            return results.swap_remove(denied).map(|_| Vec::new());
        }

        Ok(collect_partial(
            results,
            |error| tracing::warn!(%error, item = "repository", "Skipping failed Bitbucket item"),
        )?
        .into_iter()
        .flatten()
        .collect())
    }

    async fn selected_pipeline(&self, full_name: &str) -> PluginResult<Option<Pipeline>> {
        let repo = self.client()?.get_repository(full_name).await?;
        self.repository_pipeline(&repo).await
    }

    async fn repository_pipeline(
        &self, repo: &types::Repository,
    ) -> PluginResult<Option<Pipeline>> {
        let client = self.client()?;
        let pipelines = client
            .list_pipelines(&repo.workspace.slug, &repo.slug, 1)
            .await?;
        let latest = pipelines.first();
        if latest.is_none()
            && !client
                .has_pipelines_file(&repo.workspace.slug, &repo.slug)
                .await
                .unwrap_or(true)
        {
            return Ok(None);
        }
        Ok(Some(mapper::map_pipeline(repo, latest)))
    }
}

async fn search_scope(
    client: &BitbucketClient, org: Option<&str>,
) -> PluginResult<Vec<types::Repository>> {
    const MAX_PAGES: usize = 50;
    const PAGE_SIZE: usize = 100;

    let Some(workspace) = org else {
        let everything = PaginationParams {
            page: 1,
            page_size: usize::MAX,
        };
        return Ok(client.list_all_repositories(&everything).await?.items);
    };

    let mut repos = Vec::new();
    for page in 1..=MAX_PAGES {
        let params = PaginationParams {
            page,
            page_size: PAGE_SIZE,
        };
        let response = client.list_repositories(workspace, &params).await?;
        let fetched = response.items.len();
        repos.extend(response.items);
        if fetched < PAGE_SIZE {
            break;
        }
        if page == MAX_PAGES {
            tracing::warn!(
                workspace,
                limit = MAX_PAGES * PAGE_SIZE,
                "Bitbucket repository search truncated at the page cap"
            );
        }
    }
    Ok(repos)
}
