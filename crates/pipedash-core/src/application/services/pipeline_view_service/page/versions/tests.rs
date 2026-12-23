use std::collections::HashSet;

use serde_json::json;

use super::super::Snapshot;
use super::build_version_board;
use super::images::short_tag;
use crate::application::test_support::pipeline;
use crate::application::test_support::plugins::registry;
use crate::domain::{
    AppVersion,
    Pipeline,
    PipelineStatus,
    ProviderSummary,
    ServiceVersions,
    VersionBoard,
    VersionQuery,
};

fn provider() -> ProviderSummary {
    serde_json::from_value(json!({
        "id": 1, "name": "Stub One", "provider_type": "stub", "icon": null,
        "pipeline_count": 0, "last_updated": null, "refresh_interval": 30,
        "configured_repositories": [], "last_fetch_status": "success",
        "last_fetch_error": null, "last_fetch_at": null, "version": 1
    }))
    .unwrap()
}

fn app(environment: &str, service: &str, images: &[&str]) -> Pipeline {
    let mut app = pipeline(
        1,
        &format!("{environment}-{service}"),
        PipelineStatus::Success,
    );
    app.metadata.insert("service".into(), json!(service));
    app.metadata
        .insert("environment".into(), json!(environment));
    if !images.is_empty() {
        app.metadata.insert("images".into(), json!(images));
    }
    app
}

fn board_with(pipelines: Vec<Pipeline>, hidden: &[&str], q: VersionQuery) -> VersionBoard {
    let s = Snapshot {
        pipelines,
        providers: vec![provider()],
        views: Vec::new(),
        hidden: hidden
            .iter()
            .map(|id| id.to_string())
            .collect::<HashSet<_>>(),
        pins: Vec::new(),
        registry: registry(),
    };
    build_version_board(&s, &q)
}

fn board(pipelines: Vec<Pipeline>) -> VersionBoard {
    board_with(pipelines, &[], VersionQuery::default())
}

fn names(b: &VersionBoard) -> Vec<&str> {
    b.services.iter().map(|s| s.service.as_str()).collect()
}

fn service<'a>(b: &'a VersionBoard, name: &str) -> &'a ServiceVersions {
    b.services.iter().find(|s| s.service == name).unwrap()
}

fn first(b: &VersionBoard) -> &AppVersion {
    &b.services[0].cells[0].apps[0]
}

fn main_images(app: &AppVersion) -> Vec<&str> {
    app.main.iter().map(|i| i.image.as_str()).collect()
}

fn other_images(app: &AppVersion) -> Vec<&str> {
    app.others.iter().map(|i| i.image.as_str()).collect()
}

#[test]
fn groups_apps_by_service_and_environment() {
    let mut detailed = app("dev", "web", &["acme/web:1"]);
    for (key, value) in [
        ("sync_status", "Synced"),
        ("health_status", "Healthy"),
        ("last_sync_time", "2026-12-20T10:00:00+00:00"),
        ("current_revision", "abc123"),
        ("destination_namespace", "web-ns"),
        ("destination_cluster", "https://10.0.0.1"),
    ] {
        detailed.metadata.insert(key.into(), json!(value));
    }
    let id = detailed.id.clone();
    let b = board(vec![
        app("qa", "web", &["acme/web:2"]),
        detailed,
        app("dev", "api", &["acme/api:1"]),
    ]);

    assert_eq!(names(&b), ["api", "web"]);
    assert_eq!(b.total, 2);
    assert!(b.updated_at.is_some());
    let api = service(&b, "api");
    assert_eq!(api.cells.len(), 2);
    assert!(api.cells[1].apps.is_empty());
    let web = &service(&b, "web").cells[0].apps[0];
    assert_eq!(web.pipeline_id, id);
    assert_eq!(web.sync_status.as_deref(), Some("Synced"));
    assert_eq!(web.health_status.as_deref(), Some("Healthy"));
    assert_eq!(
        web.last_sync_time.as_deref(),
        Some("2026-12-20T10:00:00+00:00")
    );
    assert_eq!(web.revision.as_deref(), Some("abc123"));
    assert_eq!(web.namespace.as_deref(), Some("web-ns"));
    assert_eq!(web.cluster.as_deref(), Some("https://10.0.0.1"));
}

#[test]
fn columns_follow_the_known_order() {
    let b = board(
        [
            "training", "alpha", "prod", "staging", "uat", "zeta", "qa", "dev",
        ]
        .iter()
        .map(|e| app(e, "web", &["acme/web:1"]))
        .collect(),
    );
    assert_eq!(
        b.environments,
        ["dev", "qa", "uat", "staging", "training", "prod", "alpha", "zeta"]
    );
}

#[test]
fn main_image_matches_the_service_name() {
    let by_repository = board(vec![app(
        "qa",
        "voucher",
        &["busybox:1.30", "acme/voucher:9"],
    )]);
    assert_eq!(main_images(first(&by_repository)), ["acme/voucher:9"]);
    assert_eq!(other_images(first(&by_repository)), ["busybox:1.30"]);

    let by_tag = board(vec![app(
        "qa",
        "7-master",
        &["acme/micro:release-7-master.prod.1.0", "postgres:12"],
    )]);
    assert_eq!(
        main_images(first(&by_tag)),
        ["acme/micro:release-7-master.prod.1.0"]
    );
}

#[test]
fn helpers_shared_by_three_services_are_not_main() {
    let b = board(vec![
        app("dev", "one", &["busybox:1", "acme/x:1"]),
        app("dev", "two", &["busybox:1", "acme/y:1"]),
        app("dev", "three", &["busybox:1", "acme/z:1"]),
    ]);
    let one = &service(&b, "one").cells[0].apps[0];
    assert_eq!(main_images(one), ["acme/x:1"]);
    assert_eq!(other_images(one), ["busybox:1"]);
}

#[test]
fn an_app_with_only_shared_images_shows_them() {
    let b = board(vec![
        app("dev", "db-one", &["postgres:12"]),
        app("dev", "db-two", &["postgres:12"]),
        app("dev", "db-three", &["postgres:12"]),
    ]);
    assert_eq!(main_images(first(&b)), ["postgres:12"]);
    assert!(first(&b).others.is_empty());
}

#[test]
fn short_tag_drops_the_service_prefix() {
    assert_eq!(
        short_tag(
            "acme/micro:release-7-security.feature.LAB.7082.1.0.2",
            "7-security"
        ),
        "feature.LAB.7082.1.0.2"
    );
    assert_eq!(short_tag("postgres:12.16", "7-security"), "12.16");
}

#[test]
fn port_and_digest_are_not_tags() {
    let digest = "sha256:0123456789abcdef0123456789abcdef";
    assert_eq!(short_tag("reg:5000/a/b", "b"), "latest");
    assert_eq!(short_tag("reg:5000/a/b:1.2", "b"), "1.2");
    assert_eq!(short_tag(&format!("a/b:1.2@{digest}"), "b"), "1.2");
    assert_eq!(
        short_tag(&format!("a/b@{digest}"), "b"),
        "sha256:0123456789ab"
    );
}

#[test]
fn similar_service_names_do_not_match() {
    let b = board(vec![app(
        "qa",
        "7-security",
        &[
            "acme/micro:release-7-security-portal.prod.1",
            "acme/micro:release-7-security.prod.2",
        ],
    )]);
    assert_eq!(
        main_images(first(&b)),
        ["acme/micro:release-7-security.prod.2"]
    );
    let tag = "release-17-security.prod.2";
    assert_eq!(short_tag(&format!("acme/micro:{tag}"), "7-security"), tag);
}

#[test]
fn one_image_with_two_tags_is_marked() {
    let b = board(vec![
        app("dev", "web", &["acme/web:1", "acme/web:2"]),
        app("dev", "api", &["acme/api:1", "acme/job:2"]),
    ]);
    assert!(service(&b, "web").cells[0].apps[0].multiple_versions);
    assert!(!service(&b, "api").cells[0].apps[0].multiple_versions);
}

#[test]
fn differs_ignores_empty_cells() {
    let pipelines = || {
        vec![
            app("dev", "same", &["acme/same:1"]),
            app("qa", "same", &["acme/same:1"]),
            app("uat", "same", &[]),
            app("dev", "drift", &["acme/drift:1"]),
            app("qa", "drift", &["acme/drift:2"]),
            app("dev", "alone", &["acme/alone:1"]),
        ]
    };
    let b = board(pipelines());
    assert!(service(&b, "drift").differs);
    assert!(!service(&b, "same").differs);
    assert!(!service(&b, "alone").differs);

    let q = VersionQuery {
        only_different: true,
        environment: Some("qa".into()),
        ..Default::default()
    };
    let b = board_with(pipelines(), &[], q);
    assert_eq!(names(&b), ["drift"]);
    assert_eq!(b.environments, ["qa"]);
    assert_eq!(b.all_environments, ["dev", "qa", "uat"]);
    assert_eq!(b.services[0].cells.len(), 1);
}

#[test]
fn search_matches_service_image_or_tag() {
    let found = |search: &str| {
        let q = VersionQuery {
            search: Some(search.into()),
            ..Default::default()
        };
        let b = board_with(
            vec![
                app("dev", "web", &["acme/web:release-web.LAB.7082.1"]),
                app("qa", "web", &["acme/web:release-web.prod.1"]),
                app("dev", "api", &["acme/api:3", "redis:7"]),
            ],
            &[],
            q,
        );
        assert_eq!(b.total, 2);
        names(&b).join(",")
    };
    assert_eq!(found(" lab.7082 "), "web");
    assert_eq!(found("API"), "api");
    assert_eq!(found("redis"), "api");
    assert_eq!(found(""), "api,web");
    assert_eq!(found("nothing"), "");
}

#[test]
fn apps_without_images_need_the_switch() {
    let pipelines = || vec![app("dev", "web", &["acme/web:1"]), app("dev", "cron", &[])];
    assert_eq!(names(&board(pipelines())), ["web"]);
    let q = VersionQuery {
        show_empty: true,
        ..Default::default()
    };
    assert_eq!(names(&board_with(pipelines(), &[], q)), ["cron", "web"]);
}

#[test]
fn two_apps_in_one_cell_are_both_listed() {
    let mut second = app("dev", "web", &["acme/web:2"]);
    second.id = "stub__1__other-web".into();
    second.name = "other-web".into();
    let b = board(vec![app("dev", "web", &["acme/web:1"]), second]);
    let apps: Vec<&str> = b.services[0].cells[0]
        .apps
        .iter()
        .map(|a| a.name.as_str())
        .collect();
    assert_eq!(apps, ["dev-web", "other-web"]);
}

#[test]
fn pipelines_without_the_metadata_are_skipped() {
    let b = board(vec![pipeline(1, "build", PipelineStatus::Success)]);
    assert!(b.services.is_empty());
    assert!(b.environments.is_empty());
    assert_eq!(b.updated_at, None);
}

#[test]
fn hidden_pipelines_are_excluded() {
    let hidden = app("dev", "web", &["acme/web:1"]);
    let id = hidden.id.clone();
    let b = board_with(vec![hidden], &[&id], VersionQuery::default());
    assert!(b.services.is_empty());
}

#[test]
fn main_images_from_several_repositories_keep_their_names() {
    let b = board(vec![
        app("dev", "cache", &["library/redis:7", "postgres:12"]),
        app("dev", "web", &["acme/web:1", "busybox:1"]),
    ]);
    let tags = |name: &str| -> Vec<String> {
        service(&b, name).cells[0].apps[0]
            .main
            .iter()
            .map(|i| i.short_tag.clone())
            .collect()
    };
    assert_eq!(tags("cache"), ["redis:7", "postgres:12"]);
    assert_eq!(tags("web"), ["1"]);
}

#[test]
fn apps_without_images_are_counted_either_way() {
    for show_empty in [false, true] {
        let q = VersionQuery {
            show_empty,
            search: Some("web".into()),
            ..Default::default()
        };
        let b = board_with(
            vec![
                app("dev", "web", &["acme/web:1"]),
                app("qa", "web", &[]),
                app("dev", "cron", &[]),
            ],
            &[],
            q,
        );
        assert_eq!(b.without_images, 2);
    }
}
