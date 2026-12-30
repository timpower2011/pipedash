use chrono::TimeZone;

use super::*;

fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 30, 12, 0, 0).unwrap()
}

fn repo(slug: &str, updated: Option<DateTime<Utc>>) -> Repository {
    serde_json::from_value(serde_json::json!({
        "uuid": format!("{{{slug}}}"), "name": slug,
        "full_name": format!("ws/{slug}"), "slug": slug,
        "workspace": {"uuid": "{ws}", "slug": "ws", "name": "ws"},
        "links": {"html": {"href": "http://host/ws"}},
        "updated_on": updated
    }))
    .unwrap()
}

fn run(number: i64, state: &str, created: DateTime<Utc>) -> Pipeline {
    serde_json::from_value(serde_json::json!({
        "uuid": format!("{{{number}}}"), "build_number": number,
        "state": {"name": state, "result": {"name": "SUCCESSFUL"}},
        "target": {"type": "pipeline_ref_target", "ref_name": "main"},
        "created_on": created, "links": {}
    }))
    .unwrap()
}

fn is_due(updated: DateTime<Utc>, checked: DateTime<Utc>, runs: Vec<Pipeline>) -> bool {
    let activity = Activity::default();
    activity.replace(vec![repo("web", Some(updated))], now());
    activity.record("ws/web", checked, runs, true);
    !activity.due(now()).is_empty()
}

#[test]
fn a_repository_is_checked_once_and_then_left_alone() {
    let activity = Activity::default();
    activity.replace(vec![repo("web", None)], now());
    assert_eq!(activity.due(now()).len(), 1);

    activity.record("ws/web", now(), Vec::new(), true);
    assert!(activity.due(now()).is_empty());
}

#[test]
fn a_push_is_checked_until_its_run_had_time_to_appear() {
    let quiet = now() - Duration::days(9);
    let checked = now() - Duration::minutes(1);

    assert!(!is_due(quiet, checked, Vec::new()));
    assert!(is_due(now(), checked, Vec::new()));
    assert!(is_due(checked - Duration::seconds(30), checked, Vec::new()));
    assert!(!is_due(checked - Duration::minutes(3), checked, Vec::new()));
}

#[test]
fn active_repositories_are_rechecked_every_five_minutes_and_quiet_ones_hourly() {
    let hours_ago = now() - Duration::hours(5);
    let days_ago = now() - Duration::days(5);
    let six = now() - Duration::minutes(6);

    assert!(is_due(hours_ago, six, Vec::new()));
    assert!(!is_due(hours_ago, now() - Duration::minutes(4), Vec::new()));
    assert!(!is_due(days_ago, six, Vec::new()));
    assert!(is_due(days_ago, now() - Duration::minutes(61), Vec::new()));
    assert!(is_due(days_ago, six, vec![run(1, "COMPLETED", hours_ago)]));
}

#[test]
fn running_runs_are_followed_but_a_long_wait_for_approval_is_not() {
    let days_ago = now() - Duration::days(5);
    let checked = now() - Duration::seconds(30);

    let older_still_running = vec![
        run(2, "COMPLETED", days_ago),
        run(1, "IN_PROGRESS", days_ago),
    ];
    assert!(is_due(days_ago, checked, older_still_running));
    assert!(is_due(
        days_ago,
        checked,
        vec![run(1, "PENDING", now() - Duration::minutes(10))]
    ));
    assert!(!is_due(days_ago, checked, vec![run(1, "PAUSED", days_ago)]));
    assert!(!is_due(days_ago, checked, vec![run(1, "HALTED", days_ago)]));
    assert!(is_due(
        days_ago,
        checked,
        vec![run(1, "HALTED", now() - Duration::minutes(10))]
    ));
}

#[test]
fn a_new_walk_drops_missing_repositories_and_keeps_known_checks() {
    let activity = Activity::default();
    activity.replace(vec![repo("web", None), repo("gone", None)], now());
    for name in ["ws/web", "ws/gone"] {
        activity.record(name, now(), vec![run(1, "COMPLETED", now())], true);
    }

    activity.replace(vec![repo("web", None), repo("new", None)], now());

    let names = |repos: Vec<Repository>| -> Vec<String> {
        repos.into_iter().map(|repo| repo.slug).collect()
    };
    assert_eq!(names(activity.due(now())), ["new"]);
    assert_eq!(activity.pipelines().len(), 1);
}

#[test]
fn recent_runs_are_served_from_the_last_check() {
    let activity = Activity::default();
    activity.replace(vec![repo("web", None), repo("api", None)], now());
    activity.record(
        "ws/web",
        now(),
        vec![run(2, "COMPLETED", now()), run(1, "COMPLETED", now())],
        true,
    );

    let ids = ["ws__web", "ws__api", "ws__other"].map(String::from);
    let all = activity.recent_runs(&ids, 50);
    assert_eq!(all.len(), 1);
    assert_eq!(all["ws__web"].len(), 2);
    assert_eq!(activity.recent_runs(&ids, 1)["ws__web"][0].run_number, 2);
}
