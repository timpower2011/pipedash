use std::borrow::Cow;
use std::collections::{
    BTreeSet,
    HashMap,
};

use chrono::{
    DateTime,
    Utc,
};

use super::context::Context;
use super::filters::Filters;
use super::membership::Item;
use super::sort::natural_cmp;
use super::Snapshot;
use crate::domain::{
    DateRange,
    LiveBoard,
    LiveCounts,
    LiveRow,
    Pipeline,
    PipelineRun,
    PipelineStatus,
    PipelineViewQuery,
    ViewFacets,
    ViewPipeline,
};

const MAX_ROWS: usize = 200;

fn is_active(status: &PipelineStatus) -> bool {
    matches!(status, PipelineStatus::Running | PipelineStatus::Pending)
}

fn rank(status: &PipelineStatus) -> u8 {
    match status {
        PipelineStatus::Running => 0,
        PipelineStatus::Pending => 1,
        PipelineStatus::Failed => 2,
        PipelineStatus::Degraded => 3,
        PipelineStatus::Success => 4,
        PipelineStatus::Cancelled => 5,
        PipelineStatus::Skipped => 6,
    }
}

struct Entry<'a> {
    index: usize,
    pipeline: Cow<'a, Pipeline>,
    run_number: Option<i64>,
    newest: bool,
}

impl Entry<'_> {
    fn in_window(&self, cutoff: Option<DateTime<Utc>>) -> bool {
        let status = &self.pipeline.status;
        *status == PipelineStatus::Running
            || self.pipeline.last_run.is_some_and(|last| {
                (self.newest && is_active(status)) || cutoff.is_none_or(|cutoff| last >= cutoff)
            })
    }
}

fn run_entry<'a>(index: usize, pipeline: &Pipeline, run: &PipelineRun, newest: bool) -> Entry<'a> {
    let own = |marked: &Option<String>| marked.clone().filter(|id| *id == run.id);
    Entry {
        index,
        pipeline: Cow::Owned(Pipeline {
            status: run.status.clone(),
            last_run: Some(run.started_at),
            branch: run.branch.clone(),
            overdue_run: own(&pipeline.overdue_run),
            stuck_queue_run: own(&pipeline.stuck_queue_run),
            cadence: pipeline.cadence.filter(|_| newest),
            ..pipeline.clone()
        }),
        run_number: Some(run.run_number),
        newest,
    }
}

fn entries<'a>(
    index: usize, item: &Item<'a>, runs: &HashMap<String, Vec<PipelineRun>>,
) -> Vec<Entry<'a>> {
    match runs.get(&item.pipeline.id) {
        Some(runs) if !runs.is_empty() => runs
            .iter()
            .enumerate()
            .map(|(age, run)| run_entry(index, item.pipeline, run, age == 0))
            .collect(),
        _ => vec![Entry {
            index,
            pipeline: Cow::Borrowed(item.pipeline),
            run_number: None,
            newest: true,
        }],
    }
}

fn matches(base: &Filters, item: &Item<'_>, entry: &Entry<'_>) -> bool {
    base.matches(&Item {
        pipeline: &entry.pipeline,
        provider: item.provider,
        organization: item.organization.clone(),
        repo: item.repo.clone(),
        hidden: item.hidden,
    })
}

fn tally(counts: &mut LiveCounts, status: &PipelineStatus) {
    match status {
        PipelineStatus::Running => counts.running += 1,
        PipelineStatus::Pending => counts.queued += 1,
        PipelineStatus::Success => counts.success += 1,
        PipelineStatus::Failed => counts.failed += 1,
        _ => {}
    }
}

fn facets(ctx: &Context<'_>) -> ViewFacets {
    let visible = ctx.items.iter().filter(|item| !item.hidden);
    let mut organizations = BTreeSet::new();
    let mut providers = BTreeSet::new();
    for item in visible {
        organizations.insert(item.organization.clone());
        providers.insert(item.provider.id);
    }
    let mut provider_ids: Vec<i64> = providers.into_iter().collect();
    provider_ids.sort_by(|a, b| natural_cmp(ctx.provider_name(*a), ctx.provider_name(*b)));
    ViewFacets {
        organizations: organizations.into_iter().collect(),
        provider_ids,
    }
}

pub(in crate::application::services::pipeline_view_service) fn build_live_board(
    s: &Snapshot, runs: &HashMap<String, Vec<PipelineRun>>, q: &PipelineViewQuery,
    now: DateTime<Utc>,
) -> LiveBoard {
    let ctx = Context::new(s);
    let base = Filters::new(
        &PipelineViewQuery {
            statuses: Vec::new(),
            date_range: None,
            ..q.clone()
        },
        now,
    );
    let cutoff = (!q.all_time).then(|| {
        q.date_range
            .unwrap_or(DateRange::Day)
            .cutoff(q.utc_offset_minutes, now)
    });

    let mut counts = LiveCounts::default();
    let mut rows: Vec<Entry<'_>> = Vec::new();
    for (index, item) in ctx.items.iter().enumerate() {
        if item.hidden {
            continue;
        }
        for entry in entries(index, item, runs) {
            if !entry.in_window(cutoff) || !matches(&base, item, &entry) {
                continue;
            }
            let status = &entry.pipeline.status;
            tally(&mut counts, status);
            if q.statuses.is_empty() || q.statuses.contains(status) {
                rows.push(entry);
            }
        }
    }

    rows.sort_by(|a, b| {
        let (pa, pb) = (&a.pipeline, &b.pipeline);
        rank(&pa.status)
            .cmp(&rank(&pb.status))
            .then_with(|| pa.last_run.is_some().cmp(&pb.last_run.is_some()))
            .then_with(|| pb.last_run.cmp(&pa.last_run))
            .then_with(|| natural_cmp(&pa.name, &pb.name))
            .then_with(|| b.run_number.cmp(&a.run_number))
    });
    let total = rows.len();
    let active = rows
        .iter()
        .filter(|row| is_active(&row.pipeline.status))
        .count();
    let mut finished_left = MAX_ROWS.saturating_sub(active);
    rows.retain(|row| {
        if is_active(&row.pipeline.status) {
            return true;
        }
        let keep = finished_left > 0;
        finished_left = finished_left.saturating_sub(1);
        keep
    });

    LiveBoard {
        counts,
        rows: rows
            .into_iter()
            .map(|row| LiveRow {
                run_number: row.run_number,
                pipeline: ViewPipeline {
                    pipeline: row.pipeline.into_owned(),
                    ..ctx.view_pipeline(row.index)
                },
            })
            .collect(),
        total,
        facets: facets(&ctx),
        updated_at: ctx
            .items
            .iter()
            .filter(|item| !item.hidden)
            .map(|item| item.pipeline.last_updated)
            .max(),
    }
}

#[cfg(test)]
mod tests;
