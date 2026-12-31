//! The Light section's Auto on several frames. Pressed with more than
//! one selected, the open frame takes it at once where its develop is
//! up; the others are developed one at a time on the worker
//! ([`Job::AutoLight`]), each under its own edit, and each takes its own
//! five sliders as one step of its own history, named as the button's.
//!
//! The window keeps the queue: a frame is sent once the one before has
//! landed, and only where it still stands as it did at the press, its
//! edit and its turn, which is looked at again as its light lands. So a
//! frame changed meanwhile is left as it is, and a Stop, a deletion, or
//! another folder needs nothing taken out of the worker's queue.

use std::collections::VecDeque;
use std::rc::Rc;

use greycard_core::stop::Stop;
use greycard_edit::auto::LightChanges;
use greycard_edit::{Edit, Order};

use crate::jobs::Kind;
use crate::panel::browser::{chosen_frames, file_name, show_badges, show_thumb, thumb_turns};
use crate::panel::edit::read_edit;
use crate::panel::viewport;
use crate::versions::Key as Frame;
use crate::worker::{AutoLightJob, Job, NoAutoLight, Worker};
use crate::{App, Shared, State, tr};

#[derive(Debug, Default)]
pub(crate) struct All {
    run: Option<Run>,
    /// The last run's number, so an answer for one stopped is let go.
    runs: u64,
}

/// The frames of a press still to take their light, and what came of
/// the rest.
#[derive(Debug, Default)]
struct Run {
    id: u64,
    waiting: VecDeque<Waiting>,
    /// The one the worker has.
    sent: Option<Waiting>,
    stop: Stop,
    count: Count,
}

/// A frame as it stood at the press.
#[derive(Debug, Clone)]
struct Waiting {
    frame: Frame,
    edit: Edit,
    turn: u8,
    /// The press: its step stands in the session's order there.
    at: Order,
}

#[derive(Debug, Default)]
struct Count {
    /// Those with Auto's light, the ones that had it already among them.
    set: usize,
    not_raw: usize,
    read_only: usize,
    /// Edited or turned between the press and their answer.
    changed: usize,
    /// No longer listed: deleted, moved, or another folder's now.
    gone: usize,
    /// The ones that could not be read or developed, and why.
    failed: Vec<(String, String)>,
}

impl Count {
    /// The raws done with, of the row's total.
    fn done(&self) -> usize {
        self.set + self.changed + self.gone + self.failed.len()
    }

    fn words(&self) -> String {
        // Status line: Auto in the Light section, pressed on several frames
        let mut said = tr!("Auto set on {n} frame" | "Auto set on {n} frames" % self.set);
        let mut more = |n: usize, words: String| {
            if n > 0 {
                said.push_str(&words);
            }
        };
        // Status line: ends "Auto set on 74 frames", as the next four do
        more(
            self.not_raw,
            tr!(", {n} not raw" | ", {n} not raw" % self.not_raw),
        );
        more(
            self.read_only,
            tr!(", {n} read-only" | ", {n} read-only" % self.read_only),
        );
        more(
            self.changed,
            tr!(", {n} changed meanwhile" | ", {n} changed meanwhile" % self.changed),
        );
        more(
            self.gone,
            tr!(", {n} missing" | ", {n} missing" % self.gone),
        );
        let failed = self.failed.len();
        more(failed, tr!(", {n} failed" | ", {n} failed" % failed));
        said
    }
}

/// Whether Auto works on the file at `path`: a raw's alone.
fn takes_auto(path: &std::path::Path) -> bool {
    !greycard_core::picture::is_picture_path(path)
}

/// Whether the button works for the selection `chosen` whatever the open
/// frame is: several, a raw among them.
pub(crate) fn on_selection(st: &State, chosen: &[usize]) -> bool {
    chosen.len() > 1 && (chosen.iter()).any(|&c| st.path_at(c).is_some_and(|p| takes_auto(p)))
}

/// The button. One frame selected, or the frames in a view that takes no
/// Auto (culling, the export queue): the open frame's own.
pub(crate) fn pressed(state: &Rc<Shared>, app: &App, worker: &Rc<Worker>) {
    let frames: Vec<Frame> = {
        let mut st = state.borrow_mut();
        let chosen = chosen_frames(&st);
        if chosen.len() < 2 || st.culling.cull.is_some() || crate::panel::queue_view::frozen(&st) {
            viewport::auto_light(&mut st, app, worker);
            return;
        }
        chosen.into_iter().filter_map(|c| st.key_of(c)).collect()
    };
    crate::rows::request(
        state,
        app,
        worker,
        frames,
        crate::rows::Scope::Line,
        crate::rows::Request::AutoLight,
        Box::new(|state, app, worker, at| {
            let cells: Vec<usize> = at.into_iter().flatten().collect();
            begin(&mut state.borrow_mut(), app, worker, &cells);
        }),
    );
}

/// Auto over `cells`, their sidecars read: added to the run under way,
/// if any, but for those it still has waiting.
fn begin(st: &mut State, app: &App, worker: &Worker, cells: &[usize]) {
    let at = Order::act();
    let mut run = st.work.auto_light.run.take().unwrap_or_else(|| {
        st.work.auto_light.runs += 1;
        Run {
            id: st.work.auto_light.runs,
            ..Run::default()
        }
    });
    for &c in cells {
        let Some(frame) = st.key_of(c) else {
            continue;
        };
        if (run.sent.iter().chain(&run.waiting)).any(|w| w.frame == frame) {
            continue;
        }
        if !takes_auto(&frame.path) {
            run.count.not_raw += 1;
            continue;
        }
        if !crate::rows::is_loaded(st, c) {
            let why = tr!("its sidecar could not be read");
            run.count.failed.push((frame.said(), why));
            continue;
        }
        if st.sidecar_at(c).is_some_and(|s| s.read_only()) {
            tracing::info!("auto light: {} is read-only", frame.said());
            run.count.read_only += 1;
            continue;
        }
        if on_panel(st, c) {
            // What the panel owes the history is recorded first, so the
            // frame is waited on as it is seen.
            let edit = read_edit(app, &st.develop.edit, st.develop.target);
            crate::panel::edit::save_edit(st, edit);
            if viewport::auto_light(st, app, worker) {
                run.count.set += 1;
                continue;
            }
        }
        // As a sync's target: an older build's sidecar brought up to
        // date, and the blend a first open would seed it with, so an open
        // of it while it waits changes nothing.
        crate::panel::browser::migrate_frame(st, c);
        if crate::rows::wants_seed(st, c)
            && let Some(p) = crate::panel::sync::probe(st, c)
        {
            crate::rows::seed_landed(st, c, greycard_edit::Noise::blend_for_iso(p.iso));
        }
        let turn = st.sidecar_at(c).map(|s| s.turn);
        // None of a frame whose masks wait on its shape (§724).
        let edit = st.line(c).and_then(|l| l.ready().cloned());
        let (Some(turn), Some(edit)) = (turn, edit) else {
            let why = tr!("its shape could not be read");
            run.count.failed.push((frame.said(), why));
            continue;
        };
        run.waiting.push_back(Waiting {
            frame,
            edit,
            turn,
            at,
        });
    }
    if !run.waiting.is_empty() && st.work.jobs.running_of(Kind::AutoLight).is_none() {
        // Jobs list: Auto in the Light section, on several frames
        let name = tr!("Auto light");
        st.work.jobs.start_work(name, 0, Kind::AutoLight, true);
    }
    st.work.auto_light.run = Some(run);
    next(st, app, worker);
}

/// The panel holds cell `c`'s own edit, outside culling.
fn on_panel(st: &State, c: usize) -> bool {
    st.current == Some(c) && st.culling.cull.is_none() && crate::rows::panel_is_frames(st, c)
}

/// The cell of a frame that is still listed, its sidecar in memory.
fn cell(st: &State, frame: &Frame) -> Option<usize> {
    if crate::panel::queue_view::frozen(st) {
        return None;
    }
    st.find_cell(frame)
        .filter(|&c| crate::rows::is_loaded(st, c))
}

/// Whether cell `c` stands as it did at the press, on the panel too, and
/// may be written.
fn as_pressed(st: &State, app: &App, c: usize, w: &Waiting) -> bool {
    st.sidecar_at(c)
        .is_some_and(|s| s.turn == w.turn && !s.read_only())
        && st.line(c).is_some_and(|l| l.ready() == Some(&w.edit))
        && (!on_panel(st, c) || read_edit(app, &st.develop.edit, st.develop.target) == w.edit)
}

/// The next frame that still stands as it did sent to the worker, or the
/// run ended after the last.
fn next(st: &mut State, app: &App, worker: &Worker) {
    let Some(mut run) = st.work.auto_light.run.take() else {
        return;
    };
    while run.sent.is_none()
        && let Some(w) = run.waiting.pop_front()
    {
        match cell(st, &w.frame) {
            None if !run.waiting.iter().any(|w| cell(st, &w.frame).is_some()) => {
                run.count.gone += 1 + run.waiting.len();
                run.waiting.clear();
                // Status line and jobs list: the frames Auto still had
                // waiting are in no list now, another folder being open
                let why = tr!("Auto stopped: its frames are no longer listed");
                end(st, app, worker, &run, Some(why));
                return;
            }
            None => run.count.gone += 1,
            Some(c) if !as_pressed(st, app, c, &w) => run.count.changed += 1,
            Some(_) => {
                worker.send(Job::AutoLight(Box::new(AutoLightJob {
                    run: run.id,
                    frame: w.frame.clone(),
                    edit: w.edit.clone(),
                    turn: w.turn,
                    stop: run.stop.clone(),
                })));
                run.sent = Some(w);
            }
        }
    }
    if run.sent.is_none() {
        end(st, app, worker, &run, None);
        return;
    }
    if let Some(id) = st.work.jobs.running_of(Kind::AutoLight) {
        let done = run.count.done();
        let total = done + 1 + run.waiting.len();
        // Jobs list: Auto on several frames, by frames done
        let line = tr!("{done} of {total}", done = done, total = total);
        st.work.jobs.progress_of(id, done, total, line);
        st.work.jobs.show(app);
    }
    st.work.auto_light.run = Some(run);
}

/// `run` over, its account on the status line and on its row: `stopped`
/// says why where it did not reach its last frame.
fn end(st: &mut State, app: &App, worker: &Worker, run: &Run, stopped: Option<String>) {
    let cut = stopped.is_some();
    let said = match stopped {
        Some(why) => format!("{why}; {}", run.count.words()),
        None => run.count.words(),
    };
    tracing::info!("auto light: {said}");
    if let Some(id) = st.work.jobs.running_of(Kind::AutoLight) {
        st.work.jobs.keep_failures(id, &run.count.failed);
        st.work.jobs.finish(id, cut, said.clone());
        st.work.jobs.show(app);
        worker.auto_light_over();
    }
    app.set_status(said.into());
}

/// The row's Stop: the frames done keep their light, and the one in hand
/// and those waiting stay as they were.
pub(crate) fn stop(st: &mut State, app: &App, worker: &Worker) {
    if let Some(run) = st.work.auto_light.run.take() {
        run.stop.stop();
        // Status line and jobs list: Auto on several frames, by its Stop
        end(st, app, worker, &run, Some(tr!("Auto stopped")));
    }
}

/// The worker's answer for `frame` of run `id`: its light set where the
/// frame still stands as it was sent, and the next one sent.
pub(crate) fn landed(
    st: &mut State,
    app: &App,
    worker: &Worker,
    id: u64,
    frame: &Frame,
    found: Result<LightChanges, NoAutoLight>,
) {
    let Some(mut run) = (st.work.auto_light.run).take_if(|r| r.id == id) else {
        return;
    };
    let Some(w) = run.sent.take_if(|w| w.frame == *frame) else {
        st.work.auto_light.run = Some(run);
        return;
    };
    match (found, cell(st, &w.frame)) {
        (_, None) => run.count.gone += 1,
        (Ok(set), Some(c)) if as_pressed(st, app, c, &w) => {
            Order::during(w.at, || put(st, app, worker, c, w.edit, &set));
            run.count.set += 1;
        }
        (Ok(_), Some(_)) => run.count.changed += 1,
        (Err(NoAutoLight::NotRaw), _) => run.count.not_raw += 1,
        (Err(NoAutoLight::Stopped), _) => {
            debug_assert!(false, "a run stopped takes no answers");
        }
        (Err(NoAutoLight::Failed(why)), _) => {
            tracing::warn!("auto light: {}: {why}", file_name(&w.frame.path));
            run.count.failed.push((w.frame.said(), why));
        }
    }
    st.work.auto_light.run = Some(run);
    next(st, app, worker);
}

/// `set` on cell `c`, whose edit is `edit`: a step of its history and
/// its sidecar written, through the panel where the frame is on it.
/// Nothing where the light is Auto's already.
fn put(st: &mut State, app: &App, worker: &Worker, c: usize, edit: Edit, set: &LightChanges) {
    if on_panel(st, c) {
        viewport::take_auto_light(st, app, worker, c, edit, set);
        return;
    }
    let mut auto = edit.clone();
    auto.light = set.applied(&edit.light);
    if auto == edit {
        return;
    }
    if let Some(mut line) = st.line_mut(c) {
        line.record_as(auto, Some(greycard_edit::history::AUTO_LIGHT.to_string()));
    }
    if let Some(file) = st.file_at(c) {
        crate::sidecars::write_file(st, file);
    }
    let (turns, flip) = thumb_turns(st, app, c);
    show_thumb(st, app, c, turns, flip);
    show_badges(st, app, c);
}

#[cfg(test)]
mod tests;
