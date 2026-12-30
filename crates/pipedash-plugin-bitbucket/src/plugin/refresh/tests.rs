use std::sync::atomic::{
    AtomicBool,
    Ordering,
};
use std::sync::Arc;

use super::super::tests::{
    plugin_for,
    reply,
    Recorded,
    Reply,
};
use super::*;

fn repo(slug: &str, updated: &str) -> serde_json::Value {
    serde_json::json!({
        "uuid": format!("{{{slug}}}"), "name": slug,
        "full_name": format!("ws/{slug}"), "slug": slug,
        "workspace": {"uuid": "{ws}", "slug": "ws", "name": "ws"},
        "links": {"html": {"href": "http://host/ws"}},
        "updated_on": updated
    })
}

const OLD: &str = "2026-01-01T00:00:00Z";

fn page(values: Vec<serde_json::Value>) -> Reply {
    reply(
        "200 OK",
        &serde_json::json!({"values": values, "pagelen": 100}).to_string(),
    )
}

fn workspace(pushed: Arc<AtomicBool>) -> impl Fn(&str, &str) -> Reply + Send + 'static {
    move |target, _| {
        let path = target.split('?').next().unwrap_or_default();
        let after_push = pushed.load(Ordering::SeqCst);
        match path {
            "/user/workspaces" => page(vec![
                serde_json::json!({"workspace": {"uuid": "{ws}", "slug": "ws"}}),
            ]),
            "/repositories/ws" => {
                let updated = if after_push {
                    "2099-01-01T00:00:00Z"
                } else {
                    OLD
                };
                let mut repos = vec![repo("web", updated), repo("quiet", OLD), repo("bare", OLD)];
                if after_push {
                    repos.push(repo("fresh", updated));
                }
                page(repos)
            }
            "/repositories/ws/web" => reply("200 OK", &repo("web", OLD).to_string()),
            "/repositories/ws/bare/pipelines" => page(Vec::new()),
            "/repositories/ws/locked/pipelines" => reply("403 Forbidden", "{}"),
            path if path.ends_with("/pipelines") => page(
                (1..=if after_push { 3 } else { 2 })
                    .rev()
                    .map(|number| {
                        serde_json::json!({
                            "uuid": format!("{{{number}}}"), "build_number": number,
                            "state": {"name": "COMPLETED", "result": {"name": "SUCCESSFUL"}},
                            "target": {"type": "pipeline_ref_target", "ref_name": "main"},
                            "created_on": OLD, "links": {}
                        })
                    })
                    .collect(),
            ),
            _ => reply("404 Not Found", "{}"),
        }
    }
}

async fn take(recorded: &Recorded) -> Vec<String> {
    recorded
        .lock()
        .await
        .drain(..)
        .map(|request| format!("{request:?}"))
        .collect()
}

fn ids(pipelines: &[Pipeline]) -> Vec<&str> {
    pipelines.iter().map(|p| p.id.as_str()).collect()
}

fn follow_all(plugin: &mut BitbucketPlugin) {
    plugin
        .config
        .insert("follow_all_repositories".into(), "true".into());
}

#[tokio::test]
async fn following_all_ignores_the_selection_and_hides_repositories_without_runs() {
    let (mut plugin, recorded) = plugin_for(workspace(Arc::default())).await;
    follow_all(&mut plugin);
    plugin
        .config
        .insert("selected_items".into(), "ws/web".into());

    let pipelines = plugin.fetch_pipelines().await.unwrap();

    assert_eq!(ids(&pipelines), ["ws__quiet", "ws__web"]);
    let requests = take(&recorded).await;
    assert!(!requests.iter().any(|line| line.contains("/src/HEAD/")));
}

#[tokio::test]
async fn a_second_refresh_asks_only_which_repositories_changed() {
    let pushed = Arc::new(AtomicBool::new(false));
    let (mut plugin, recorded) = plugin_for(workspace(Arc::clone(&pushed))).await;
    follow_all(&mut plugin);
    plugin.fetch_pipelines().await.unwrap();
    take(&recorded).await;

    let unchanged = plugin.fetch_pipelines().await.unwrap();
    assert_eq!(ids(&unchanged), ["ws__quiet", "ws__web"]);
    let requests = take(&recorded).await;
    assert_eq!(requests.len(), 1, "{requests:?}");
    assert!(requests[0].contains("sort=-updated_on"));

    pushed.store(true, Ordering::SeqCst);
    let changed = plugin.fetch_pipelines().await.unwrap();
    assert_eq!(ids(&changed), ["ws__fresh", "ws__quiet", "ws__web"]);
    assert_eq!(take(&recorded).await.len(), 3);

    let runs = plugin
        .fetch_recent_runs(&["ws__web".to_string()], 50)
        .await
        .unwrap();
    assert_eq!(runs["ws__web"].len(), 3);
    assert!(take(&recorded).await.is_empty());
}

#[tokio::test]
async fn a_selection_is_checked_only_when_it_changed() {
    let pushed = Arc::new(AtomicBool::new(false));
    let (mut plugin, recorded) = plugin_for(workspace(Arc::clone(&pushed))).await;
    plugin
        .config
        .insert("selected_items".into(), "ws/web".into());
    plugin.fetch_pipelines().await.unwrap();
    take(&recorded).await;

    plugin.fetch_pipelines().await.unwrap();
    assert_eq!(take(&recorded).await.len(), 1);

    pushed.store(true, Ordering::SeqCst);
    let pipelines = plugin.fetch_pipelines().await.unwrap();
    assert_eq!(ids(&pipelines), ["ws__web"]);
    assert_eq!(take(&recorded).await.len(), 2);
}

#[tokio::test]
async fn a_forbidden_repository_is_not_asked_again_on_every_refresh() {
    let listing = workspace(Arc::default());
    let (mut plugin, recorded) = plugin_for(move |target, body| {
        if target.starts_with("/repositories/ws?") {
            return page(vec![repo("web", OLD), repo("locked", OLD)]);
        }
        listing(target, body)
    })
    .await;
    follow_all(&mut plugin);

    for _ in 0..2 {
        assert_eq!(ids(&plugin.fetch_pipelines().await.unwrap()), ["ws__web"]);
    }

    let requests = take(&recorded).await;
    let locked = requests.iter().filter(|line| line.contains("/locked/"));
    assert_eq!(locked.count(), 1);
}

#[tokio::test]
async fn a_failing_service_fails_the_refresh_and_keeps_finished_checks() {
    let failing = Arc::new(AtomicBool::new(true));
    let down = Arc::clone(&failing);
    let listing = workspace(Arc::default());
    let (mut plugin, _) = plugin_for(move |target, body| {
        if target.contains("/quiet/") && down.load(Ordering::SeqCst) {
            return reply("503 Service Unavailable", "{}");
        }
        listing(target, body)
    })
    .await;
    follow_all(&mut plugin);

    assert!(plugin.fetch_pipelines().await.is_err());
    assert_eq!(plugin.activity.due(chrono::Utc::now()).len(), 1);

    failing.store(false, Ordering::SeqCst);
    assert_eq!(plugin.fetch_pipelines().await.unwrap().len(), 2);
}

#[test]
fn following_all_needs_no_selection() {
    let plugin = BitbucketPlugin::new();
    let mut config = HashMap::from([("selected_items".to_string(), "ws/web".to_string())]);
    assert!(plugin.selection_required(&config));
    assert_eq!(plugin.configured_repositories(&config), ["ws/web"]);

    config.insert("follow_all_repositories".into(), "true".into());
    assert!(!plugin.selection_required(&config));
    assert!(plugin.configured_repositories(&config).is_empty());
}
