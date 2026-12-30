use std::collections::{
    HashMap,
    HashSet,
};

use chrono::{
    DateTime,
    Duration,
    Utc,
};

use super::super::Snapshot;
use super::build_live_board;
use crate::application::test_support::plugins::registry;
use crate::application::test_support::{
    pipeline,
    stub_run,
};
use crate::domain::{
    DateRange,
    LiveBoard,
    LiveCounts,
    Pipeline,
    PipelineRun,
    PipelineStatus,
    PipelineViewQuery,
    ProviderSummary,
};

fn provider(id: i64, name: &str) -> ProviderSummary {
    serde_json::from_value(serde_json::json!({
        "id": id, "name": name, "provider_type": "stub", "icon": null,
        "pipeline_count": 0, "last_updated": null, "refresh_interval": 30,
        "configured_repositories": [], "last_fetch_status": "success",
        "last_fetch_error": null, "last_fetch_at": null, "version": 1
    }))
    .unwrap()
}

fn now() -> DateTime<Utc> {
    DateTime::parse_from_rfc3339("2026-12-21T12:00:00Z")
        .unwrap()
        .with_timezone(&Utc)
}

fn ran(name: &str, status: PipelineStatus, ago: Option<Duration>) -> Pipeline {
    Pipeline {
        last_run: ago.map(|d| now() - d),
        ..pipeline(1, name, status)
    }
}

fn board_with(pipelines: Vec<Pipeline>, hidden: &[&str], q: PipelineViewQuery) -> LiveBoard {
    board_of_runs(pipelines, hidden, Vec::new(), q)
}

fn board_of_runs(
    pipelines: Vec<Pipeline>, hidden: &[&str], runs: Vec<PipelineRun>, q: PipelineViewQuery,
) -> LiveBoard {
    let mut by_pipeline: HashMap<String, Vec<PipelineRun>> = HashMap::new();
    for run in runs {
        by_pipeline
            .entry(run.pipeline_id.clone())
            .or_default()
            .push(run);
    }
    let s = Snapshot {
        pipelines,
        providers: vec![provider(1, "Stub One"), provider(2, "Stub Two")],
        views: Vec::new(),
        hidden: hidden
            .iter()
            .map(|id| id.to_string())
            .collect::<HashSet<_>>(),
        pins: Vec::new(),
        registry: registry(),
    };
    build_live_board(&s, &by_pipeline, &q, now())
}

fn board(pipelines: Vec<Pipeline>) -> LiveBoard {
    board_with(pipelines, &[], PipelineViewQuery::default())
}

fn ids(b: &LiveBoard) -> Vec<&str> {
    b.rows
        .iter()
        .map(|r| r.pipeline.pipeline.name.as_str())
        .collect()
}

fn four() -> Vec<Pipeline> {
    let hour = Some(Duration::hours(1));
    vec![
        ran("run", PipelineStatus::Running, hour),
        ran("queue", PipelineStatus::Pending, hour),
        ran("ok", PipelineStatus::Success, hour),
        ran("bad", PipelineStatus::Failed, hour),
    ]
}

fn ones() -> LiveCounts {
    LiveCounts {
        running: 1,
        queued: 1,
        success: 1,
        failed: 1,
    }
}

#[test]
fn counts_map_statuses_to_tiles() {
    let mut pipelines = four();
    pipelines.push(ran(
        "meh",
        PipelineStatus::Degraded,
        Some(Duration::hours(1)),
    ));
    let b = board(pipelines);
    assert_eq!(b.counts, ones());
    assert_eq!(b.rows.len(), 5);
}

#[test]
fn active_rows_ignore_the_window() {
    let b = board(vec![ran(
        "old",
        PipelineStatus::Running,
        Some(Duration::days(30)),
    )]);
    assert_eq!(ids(&b), vec!["old"]);
    assert_eq!(b.counts.running, 1);
}

#[test]
fn only_running_rows_ignore_the_window() {
    let old = || {
        vec![
            ran("run", PipelineStatus::Running, Some(Duration::days(30))),
            ran(
                "out-of-sync",
                PipelineStatus::Pending,
                Some(Duration::days(28)),
            ),
        ]
    };
    let b = board(old());
    assert_eq!(ids(&b), vec!["run"]);
    assert_eq!(b.counts.queued, 0);

    let all_time = PipelineViewQuery {
        all_time: true,
        ..Default::default()
    };
    assert_eq!(
        ids(&board_with(old(), &[], all_time)),
        vec!["run", "out-of-sync"]
    );
}

#[test]
fn finished_without_last_run_never_shows() {
    let b = board(vec![ran("never", PipelineStatus::Success, None)]);
    assert!(b.rows.is_empty());
    assert_eq!(b.counts.success, 0);
}

#[test]
fn finished_rows_outside_window_are_dropped() {
    let two_days = || vec![ran("ok", PipelineStatus::Success, Some(Duration::days(2)))];
    let day = PipelineViewQuery {
        date_range: Some(DateRange::Day),
        ..Default::default()
    };
    let week = PipelineViewQuery {
        date_range: Some(DateRange::Week),
        ..Default::default()
    };
    assert!(board_with(two_days(), &[], day).rows.is_empty());
    assert_eq!(ids(&board_with(two_days(), &[], week)), vec!["ok"]);
}

#[test]
fn rows_order_by_status_then_latest_activity() {
    let ago = |hours| Some(Duration::hours(hours));
    let b = board(vec![
        ran("skipped", PipelineStatus::Skipped, ago(1)),
        ran("cancelled", PipelineStatus::Cancelled, ago(1)),
        ran("ok-new", PipelineStatus::Success, ago(1)),
        ran("degraded", PipelineStatus::Degraded, ago(2)),
        ran("bad-old", PipelineStatus::Failed, ago(8)),
        ran("bad-new", PipelineStatus::Failed, ago(3)),
        ran("queued", PipelineStatus::Pending, ago(5)),
        ran("halted", PipelineStatus::Halted, ago(7)),
        ran("run-old", PipelineStatus::Running, ago(9)),
        ran("run-new", PipelineStatus::Running, ago(6)),
    ]);
    assert_eq!(
        ids(&b),
        vec![
            "run-new",
            "run-old",
            "queued",
            "halted",
            "bad-new",
            "bad-old",
            "degraded",
            "ok-new",
            "cancelled",
            "skipped"
        ]
    );
}

#[test]
fn status_filter_narrows_rows_not_counts() {
    let q = PipelineViewQuery {
        statuses: vec![PipelineStatus::Running, PipelineStatus::Pending],
        ..Default::default()
    };
    let b = board_with(four(), &[], q);
    assert_eq!(ids(&b), vec!["run", "queue"]);
    assert_eq!(b.counts, ones());
}

#[test]
fn hidden_and_unknown_provider_are_excluded() {
    let hour = Some(Duration::hours(1));
    let unknown = Pipeline {
        provider_id: 9,
        ..ran("lost", PipelineStatus::Running, hour)
    };
    let hidden = ran("secret", PipelineStatus::Running, hour);
    let hidden_id = hidden.id.clone();
    let b = board_with(
        vec![unknown, hidden],
        &[hidden_id.as_str()],
        PipelineViewQuery::default(),
    );
    assert!(b.rows.is_empty());
    assert_eq!(b.counts, LiveCounts::default());
}

#[test]
fn cap_never_cuts_active_rows() {
    let hour = Some(Duration::hours(1));
    let mut pipelines: Vec<Pipeline> = (0..210)
        .map(|i| ran(&format!("r{i}"), PipelineStatus::Running, hour))
        .collect();
    pipelines.extend((0..5).map(|i| ran(&format!("s{i}"), PipelineStatus::Success, hour)));
    let b = board(pipelines);
    assert_eq!(b.rows.len(), 210);
    assert_eq!(b.total, 215);
    assert!(b
        .rows
        .iter()
        .all(|r| r.pipeline.pipeline.status == PipelineStatus::Running));
}

#[test]
fn cap_limits_finished_rows_to_200_total() {
    let hour = Some(Duration::hours(1));
    let mut pipelines: Vec<Pipeline> = (0..3)
        .map(|i| ran(&format!("r{i}"), PipelineStatus::Running, hour))
        .collect();
    pipelines.extend((0..300).map(|i| ran(&format!("s{i}"), PipelineStatus::Success, hour)));
    let b = board(pipelines);
    assert_eq!(b.rows.len(), 200);
    assert_eq!(b.total, 303);
}

#[test]
fn updated_at_is_newest_last_updated() {
    let t1 = now() - Duration::hours(2);
    let t2 = now() - Duration::minutes(5);
    let a = Pipeline {
        last_updated: t1,
        ..ran("a", PipelineStatus::Success, Some(Duration::hours(1)))
    };
    let b = Pipeline {
        last_updated: t2,
        ..ran("b", PipelineStatus::Success, Some(Duration::hours(1)))
    };
    assert_eq!(board(vec![a, b]).updated_at, Some(t2));
    assert_eq!(board(Vec::new()).updated_at, None);
}

#[test]
fn filters_apply_to_counts() {
    let hour = Some(Duration::hours(1));
    let other = Pipeline {
        id: "stub__2__other".to_string(),
        provider_id: 2,
        ..ran("other", PipelineStatus::Running, hour)
    };
    let q = PipelineViewQuery {
        provider_id: Some(1),
        ..Default::default()
    };
    let b = board_with(
        vec![ran("mine", PipelineStatus::Running, hour), other],
        &[],
        q,
    );
    assert_eq!(ids(&b), vec!["mine"]);
    assert_eq!(b.counts.running, 1);
    assert_eq!(b.facets.provider_ids, vec![1, 2]);
}

#[test]
fn no_window_defaults_to_24h() {
    let b = board(vec![
        ran("fresh", PipelineStatus::Success, Some(Duration::hours(2))),
        ran("old", PipelineStatus::Success, Some(Duration::hours(30))),
    ]);
    assert_eq!(ids(&b), vec!["fresh"]);
    assert_eq!(b.counts.success, 1);
}

#[test]
fn all_time_shows_every_finished_run() {
    let b = board_with(
        vec![ran(
            "ancient",
            PipelineStatus::Success,
            Some(Duration::days(400)),
        )],
        &[],
        PipelineViewQuery {
            all_time: true,
            ..Default::default()
        },
    );
    assert_eq!(ids(&b), vec!["ancient"]);
    assert_eq!(b.counts.success, 1);
}

#[test]
fn a_pipeline_that_never_ran_is_not_queued() {
    let b = board(vec![
        ran("never", PipelineStatus::Pending, None),
        ran("waiting", PipelineStatus::Pending, Some(Duration::hours(3))),
        ran("starting", PipelineStatus::Running, None),
    ]);
    assert_eq!(ids(&b), vec!["starting", "waiting"]);
    assert_eq!((b.counts.queued, b.counts.running, b.total), (1, 1, 2));
}

#[test]
fn cap_keeps_an_old_active_row_on_top() {
    let mut pipelines = vec![ran("old", PipelineStatus::Running, Some(Duration::days(3)))];
    pipelines.extend((0..300).map(|i| {
        ran(
            &format!("s{i}"),
            PipelineStatus::Success,
            Some(Duration::hours(1)),
        )
    }));
    let b = board(pipelines);
    assert_eq!(b.rows.len(), 200);
    assert_eq!(ids(&b).first(), Some(&"old"));
}

#[test]
fn several_providers_can_be_picked() {
    let hour = Some(Duration::hours(1));
    let on = |id: i64, name: &str| Pipeline {
        id: format!("stub__{id}__{name}"),
        provider_id: id,
        ..ran(name, PipelineStatus::Running, hour)
    };
    let shown = |provider_id: Option<i64>, provider_ids: Vec<i64>| {
        let q = PipelineViewQuery {
            provider_id,
            provider_ids,
            ..Default::default()
        };
        board_with(vec![on(1, "one"), on(2, "two")], &[], q)
            .counts
            .running
    };
    assert_eq!(shown(None, vec![]), 2);
    assert_eq!(shown(None, vec![2]), 1);
    assert_eq!(shown(None, vec![1, 2]), 2);
    assert_eq!(shown(Some(1), vec![]), 1);
    assert_eq!(shown(None, vec![7]), 0);
}

fn web_run(number: i64, status: PipelineStatus, branch: &str, ago: Duration) -> PipelineRun {
    PipelineRun {
        status,
        branch: Some(branch.to_string()),
        started_at: now() - ago,
        ..stub_run("stub__1__web", number, 60)
    }
}

fn numbers(b: &LiveBoard) -> Vec<Option<i64>> {
    b.rows.iter().map(|r| r.run_number).collect()
}

fn web() -> Vec<Pipeline> {
    vec![ran(
        "web",
        PipelineStatus::Success,
        Some(Duration::minutes(1)),
    )]
}

#[test]
fn every_stored_run_is_its_own_row() {
    let runs = vec![
        web_run(3, PipelineStatus::Success, "v3", Duration::minutes(1)),
        web_run(2, PipelineStatus::Failed, "v2", Duration::minutes(2)),
        web_run(1, PipelineStatus::Success, "v1", Duration::days(2)),
    ];
    let mut pipelines = web();
    pipelines.push(ran(
        "app",
        PipelineStatus::Success,
        Some(Duration::minutes(3)),
    ));
    let b = board_of_runs(pipelines, &[], runs, PipelineViewQuery::default());

    assert_eq!(ids(&b), ["web", "web", "app"]);
    assert_eq!(numbers(&b), [Some(2), Some(3), None]);
    assert_eq!((b.counts.success, b.counts.failed, b.total), (2, 1, 3));
    let failed = &b.rows[0].pipeline.pipeline;
    assert_eq!(failed.status, PipelineStatus::Failed);
    assert_eq!(failed.branch.as_deref(), Some("v2"));
    assert_eq!(failed.last_run, Some(now() - Duration::minutes(2)));
}

#[test]
fn an_older_run_shows_past_the_window_only_while_it_runs() {
    let waiting = |number| web_run(number, PipelineStatus::Pending, "v", Duration::days(3));
    let running = web_run(1, PipelineStatus::Running, "v", Duration::days(4));
    let q = PipelineViewQuery::default;

    let latest = web_run(9, PipelineStatus::Success, "v", Duration::minutes(1));
    let b = board_of_runs(web(), &[], vec![latest, waiting(2), running], q());
    assert_eq!(numbers(&b), [Some(1), Some(9)]);

    let b = board_of_runs(web(), &[], vec![waiting(3), waiting(2)], q());
    assert!(b.rows.is_empty());
}

#[test]
fn search_and_status_look_at_each_run() {
    let runs = || {
        vec![
            web_run(
                2,
                PipelineStatus::Success,
                "portal.1.0",
                Duration::minutes(1),
            ),
            web_run(
                1,
                PipelineStatus::Failed,
                "console.2.0",
                Duration::minutes(2),
            ),
        ]
    };
    let search = PipelineViewQuery {
        search: Some("console".to_string()),
        ..Default::default()
    };
    let failed = PipelineViewQuery {
        statuses: vec![PipelineStatus::Failed],
        ..Default::default()
    };
    for q in [search, failed] {
        assert_eq!(numbers(&board_of_runs(web(), &[], runs(), q)), [Some(1)]);
    }
    let hidden = board_of_runs(
        web(),
        &["stub__1__web"],
        runs(),
        PipelineViewQuery::default(),
    );
    assert!(hidden.rows.is_empty());
}

#[test]
fn an_overdue_mark_stays_on_its_own_run() {
    let slow = web_run(1, PipelineStatus::Running, "v1", Duration::hours(3));
    let pipeline = Pipeline {
        overdue_run: Some(slow.id.clone()),
        ..web().remove(0)
    };
    let fresh = web_run(2, PipelineStatus::Running, "v2", Duration::minutes(1));
    let b = board_of_runs(
        vec![pipeline],
        &[],
        vec![fresh, slow],
        PipelineViewQuery::default(),
    );
    let marked: Vec<bool> = b
        .rows
        .iter()
        .map(|r| r.pipeline.pipeline.overdue_run.is_some())
        .collect();
    assert_eq!(marked, [false, true]);
}
