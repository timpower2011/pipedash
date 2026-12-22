use std::collections::BTreeSet;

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
    PipelineStatus,
    PipelineViewQuery,
    ViewFacets,
};

const MAX_ROWS: usize = 200;

fn is_active(status: &PipelineStatus) -> bool {
    matches!(status, PipelineStatus::Running | PipelineStatus::Pending)
}

fn in_window(item: &Item<'_>, cutoff: Option<DateTime<Utc>>) -> bool {
    let p = item.pipeline;
    is_active(&p.status)
        || p.last_run
            .is_some_and(|last| cutoff.is_none_or(|cutoff| last >= cutoff))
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
    s: &Snapshot, q: &PipelineViewQuery, now: DateTime<Utc>,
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
    let mut rows: Vec<usize> = Vec::new();
    for (index, item) in ctx.items.iter().enumerate() {
        if item.hidden || !base.matches(item) || !in_window(item, cutoff) {
            continue;
        }
        let status = &item.pipeline.status;
        tally(&mut counts, status);
        if q.statuses.is_empty() || q.statuses.contains(status) {
            rows.push(index);
        }
    }

    rows.sort_by(|a, b| {
        let (pa, pb) = (ctx.items[*a].pipeline, ctx.items[*b].pipeline);
        pa.last_run
            .is_some()
            .cmp(&pb.last_run.is_some())
            .then_with(|| pb.last_run.cmp(&pa.last_run))
            .then_with(|| natural_cmp(&pa.name, &pb.name))
    });
    let total = rows.len();
    let active = rows
        .iter()
        .filter(|i| is_active(&ctx.items[**i].pipeline.status))
        .count();
    let mut finished_left = MAX_ROWS.saturating_sub(active);
    rows.retain(|i| {
        if is_active(&ctx.items[*i].pipeline.status) {
            return true;
        }
        let keep = finished_left > 0;
        finished_left = finished_left.saturating_sub(1);
        keep
    });

    LiveBoard {
        counts,
        rows: rows.into_iter().map(|i| ctx.view_pipeline(i)).collect(),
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
