use std::collections::{
    BTreeMap,
    BTreeSet,
};

use serde_json::Value;

use self::images::{
    has_multiple_versions,
    SharedImages,
};
use super::membership::eligible;
use super::sort::natural_cmp;
use super::Snapshot;
use crate::domain::{
    AppVersion,
    Pipeline,
    ServiceVersions,
    VersionBoard,
    VersionCell,
    VersionQuery,
};

mod images;

const KNOWN_ORDER: [&str; 6] = ["dev", "qa", "uat", "staging", "training", "prod"];

struct Release<'a> {
    pipeline: &'a Pipeline,
    service: &'a str,
    environment: &'a str,
    images: Vec<&'a str>,
}

fn text<'a>(pipeline: &'a Pipeline, key: &str) -> Option<&'a str> {
    pipeline.metadata.get(key).and_then(Value::as_str)
}

fn release(pipeline: &Pipeline) -> Option<Release<'_>> {
    Some(Release {
        pipeline,
        service: text(pipeline, "service")?,
        environment: text(pipeline, "environment")?,
        images: pipeline
            .metadata
            .get("images")
            .and_then(Value::as_array)
            .map(|images| images.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default(),
    })
}

fn app_version(release: &Release<'_>, shared: &SharedImages<'_>) -> AppVersion {
    let detail = |key| text(release.pipeline, key).map(str::to_string);
    let (main, others) = shared.split(&release.images, release.service);
    AppVersion {
        pipeline_id: release.pipeline.id.clone(),
        name: release.pipeline.name.clone(),
        multiple_versions: has_multiple_versions(&main),
        main,
        others,
        sync_status: detail("sync_status"),
        health_status: detail("health_status"),
        last_sync_time: detail("last_sync_time"),
        revision: detail("current_revision"),
        namespace: detail("destination_namespace"),
        cluster: detail("destination_cluster"),
    }
}

fn differs(cells: &[VersionCell]) -> bool {
    let versions: BTreeSet<BTreeSet<&str>> = cells
        .iter()
        .map(|cell| {
            cell.apps
                .iter()
                .flat_map(|app| app.main.iter().map(|version| version.image.as_str()))
                .collect::<BTreeSet<_>>()
        })
        .filter(|images| !images.is_empty())
        .collect();
    versions.len() > 1
}

fn matches_search(service: &ServiceVersions, search: &str) -> bool {
    service.service.to_lowercase().contains(search)
        || service
            .cells
            .iter()
            .flat_map(|cell| &cell.apps)
            .flat_map(|app| app.main.iter().chain(&app.others))
            .any(|version| version.image.to_lowercase().contains(search))
}

fn ordered_environments(releases: &[Release<'_>]) -> Vec<String> {
    let names: BTreeSet<&str> = releases.iter().map(|r| r.environment).collect();
    let mut names: Vec<&str> = names.into_iter().collect();
    let rank = |name: &str| {
        KNOWN_ORDER
            .iter()
            .position(|known| *known == name)
            .unwrap_or(KNOWN_ORDER.len())
    };
    names.sort_by(|a, b| rank(a).cmp(&rank(b)).then_with(|| natural_cmp(a, b)));
    names.into_iter().map(str::to_string).collect()
}

pub(in crate::application::services::pipeline_view_service) fn build_version_board(
    s: &Snapshot, q: &VersionQuery,
) -> VersionBoard {
    let items = eligible(s);
    let releases: Vec<Release<'_>> = items
        .iter()
        .filter(|item| !item.hidden)
        .filter_map(|item| release(item.pipeline))
        .collect();
    let shared = SharedImages::new(
        releases
            .iter()
            .flat_map(|r| r.images.iter().map(|image| (*image, r.service))),
    );
    let all_environments = ordered_environments(&releases);

    let mut grouped: BTreeMap<&str, Vec<&Release<'_>>> = BTreeMap::new();
    for release in &releases {
        if q.show_empty || !release.images.is_empty() {
            grouped.entry(release.service).or_default().push(release);
        }
    }
    let total = grouped.len();
    let search = q
        .search
        .as_deref()
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    let environment = q.environment.as_deref().filter(|name| !name.is_empty());

    let mut services: Vec<ServiceVersions> = grouped
        .into_iter()
        .map(|(service, apps)| {
            let cells: Vec<VersionCell> = all_environments
                .iter()
                .map(|environment| {
                    let mut apps: Vec<AppVersion> = apps
                        .iter()
                        .filter(|r| r.environment == environment)
                        .map(|r| app_version(r, &shared))
                        .collect();
                    apps.sort_by(|a, b| natural_cmp(&a.name, &b.name));
                    VersionCell {
                        environment: environment.clone(),
                        apps,
                    }
                })
                .collect();
            ServiceVersions {
                service: service.to_string(),
                differs: differs(&cells),
                cells,
            }
        })
        .filter(|service| !q.only_different || service.differs)
        .collect();
    if let Some(environment) = environment {
        for service in &mut services {
            service.cells.retain(|cell| cell.environment == environment);
        }
        services.retain(|service| service.cells.iter().any(|cell| !cell.apps.is_empty()));
    }
    services.retain(|service| matches_search(service, &search));
    services.sort_by(|a, b| natural_cmp(&a.service, &b.service));

    VersionBoard {
        environments: all_environments
            .iter()
            .filter(|name| environment.is_none_or(|wanted| *name == wanted))
            .cloned()
            .collect(),
        all_environments,
        services,
        total,
        without_images: releases.iter().filter(|r| r.images.is_empty()).count(),
        updated_at: releases.iter().map(|r| r.pipeline.last_updated).max(),
    }
}

#[cfg(test)]
mod tests;
