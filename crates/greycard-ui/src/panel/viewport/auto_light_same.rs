//! The light the worker reads for a frame that isn't open
//! ([`Job::AutoLight`]) is what the button sets with the frame open and
//! finished: its fills made, its depth in, its whole sharpen done. The
//! worker is a real one on small DNGs, its models stand-ins, and the
//! button reads the window's own renderer.

use std::rc::Rc;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use greycard_core::stop::Stop;
use greycard_edit::retouch::Patch;
use greycard_edit::{Edit, Light};

use crate::testing::{heard_worker, settle, window};
use crate::versions::Key;
use crate::worker::{AutoLightJob, DepthReport, Developed, Job, Outcome, Worker};
use crate::{App, Shared, WORKER};

const WAIT: Duration = Duration::from_secs(120);

/// How far apart the two may be on a slider: one of its steps, 0.01.
const APART: f32 = 0.011;

/// A depth that grows down the frame, with no model run.
fn depth(rgb: &greycard_ai::Rgb8) -> greycard_ai::depth::Raw {
    let (w, h) = greycard_ai::depth::input_size(rgb.width, rgb.height);
    greycard_ai::depth::Raw {
        width: w,
        height: h,
        depth: (0..w * h)
            .map(|i| 1.0 + 4.0 * (i / w) as f32 / h as f32)
            .collect(),
        sky: vec![0.0; w * h],
    }
}

/// Two files alike, the first to be opened and the second never.
struct Bench {
    app: App,
    state: Rc<Shared>,
    worker: Rc<Worker>,
    heard: Receiver<Outcome>,
    files: Vec<std::path::PathBuf>,
    on_gpu: bool,
    dir: crate::testing::Scratch,
}

impl Drop for Bench {
    /// The device goes with the test, a failing one too.
    fn drop(&mut self) {
        WORKER.with(|w| *w.borrow_mut() = None);
        if let Ok(mut st) = self.state.try_borrow_mut() {
            st.develop.renderer = None;
            st.develop.pending = None;
        }
        self.worker.stop();
        crate::testing::remove_dir_retry(&self.dir);
    }
}

impl Bench {
    /// The engine's ops on `gpu`'s device where `on_gpu`; the picture is
    /// drawn from it either way.
    fn new(what: &str, gpu: &greycard_gpu::Context, on_gpu: bool) -> Self {
        let dir = crate::testing::scratch_dir(what);
        let files: Vec<_> = ["a", "b"].map(|n| dir.join(format!("{n}.dng"))).to_vec();
        // Wide enough that Auto reads one pixel in two.
        crate::testing::linear_dng(&files[0], 1100, 700, "Greycard", "Test Body");
        std::fs::copy(&files[0], &files[1]).unwrap();
        let app = window(files.len());
        let (worker, heard) = heard_worker();
        worker.models_by_test(greycard_ai::Store::at(dir.join("models")));
        worker.fill_by_test(0.5);
        worker.depth_by_test(depth);
        if on_gpu {
            worker.set_gpu(gpu.device(), gpu.queue());
        }
        WORKER.with(|w| *w.borrow_mut() = Some(worker.clone()));
        let state = crate::testing::state_with(&app, files.clone(), worker.clone());
        state.borrow_mut().develop.renderer =
            Some(crate::render::Renderer::new(gpu.device(), gpu.queue()));
        crate::panel::browser::rebuild_browser(&mut state.borrow_mut(), &app);
        settle(&app);
        Self {
            app,
            state,
            worker,
            heard,
            files,
            on_gpu,
            dir,
        }
    }

    fn hear(&self, until: Instant) -> Outcome {
        let left = until.saturating_duration_since(Instant::now());
        self.heard.recv_timeout(left).expect("the worker answers")
    }

    /// The frame opened under `edit` at `turn`, waited on until its
    /// develop is finished, and the button pressed: the light it set.
    fn button(&self, edit: &Edit, turn: u8) -> Light {
        {
            let mut st = self.state.borrow_mut();
            st.sidecars[0].turn = turn;
            st.sidecars[0].record(edit.clone());
        }
        self.app.invoke_select(0);
        settle(&self.app);
        let until = Instant::now() + WAIT;
        loop {
            let said = self.hear(until);
            let generation = self.state.borrow().develop.generation;
            let finished = match &said {
                Outcome::Failed { message, .. } => panic!("{message}"),
                Outcome::Developed {
                    generation: g,
                    fills,
                    settles,
                    image,
                    ..
                } if *g == generation => {
                    assert_eq!(matches!(image, Developed::Texture(_)), self.on_gpu);
                    fills.pending.is_empty()
                        && !fills.highlight_pending
                        && fills.depth != DepthReport::Pending
                        && !settles
                }
                _ => false,
            };
            crate::panel::deliver::deliver(&self.app, said);
            settle(&self.app);
            crate::panel::startup::land_pending(&mut self.state.borrow_mut(), &self.app);
            if finished {
                break;
            }
        }
        let steps = self.state.borrow().sidecars[0].history.len();
        self.app.invoke_light_auto();
        settle(&self.app);
        let st = self.state.borrow();
        assert_eq!(st.sidecars[0].history.len(), steps + 1, "Auto set a light");
        st.sidecars[0].current().light
    }

    /// The light the worker reads for the frame never opened.
    fn job(&self, edit: &Edit, turn: u8) -> Light {
        self.worker.send(Job::AutoLight(Box::new(AutoLightJob {
            run: 7,
            frame: Key::file(self.files[1].clone()),
            edit: edit.clone(),
            turn,
            stop: Stop::new(),
        })));
        let until = Instant::now() + WAIT;
        loop {
            if let Outcome::AutoLight { run, frame, found } = self.hear(until) {
                assert_eq!((run, &frame.path), (7, &self.files[1]));
                return found.expect("a light").applied(&edit.light);
            }
        }
    }
}

fn sliders(l: &Light) -> [f32; 5] {
    let t = &l.tone;
    [l.exposure, t.highlights, t.shadows, t.whites, t.blacks]
}

fn apart(a: &Light, b: &Light) -> f32 {
    let (a, b) = (sliders(a), sliders(b));
    (0..5).map(|i| (a[i] - b[i]).abs()).fold(0.0, f32::max)
}

/// `edit` read both ways at `turn`, on the CPU and on the GPU: the same
/// light, the button's from each.
fn the_same(what: &str, edit: &Edit, turn: u8) -> [Light; 2] {
    let gpu = greycard_gpu::Context::own().expect("a device to draw on");
    [false, true].map(|on_gpu| {
        let bench = Bench::new(&format!("auto-same-{what}-{on_gpu}"), &gpu, on_gpu);
        let button = bench.button(edit, turn);
        let job = bench.job(edit, turn);
        assert!(
            apart(&button, &job) <= APART,
            "{what}, on the GPU {on_gpu}: {button:?} and {job:?}"
        );
        button
    })
}

/// What the edit has beside `plain`'s moves Auto's light, so a job that
/// left it out would be seen.
fn matters(what: &str, edit: &Edit) {
    let plain = the_same(&format!("{what}-plain"), &Edit::default(), 0);
    let with = the_same(what, edit, 0);
    for (plain, with) in plain.iter().zip(&with) {
        assert!(apart(plain, with) > APART, "{plain:?} and {with:?}");
    }
}

#[test]
fn the_jobs_light_is_the_buttons_turned() {
    the_same("turned", &Edit::default(), 1);
}

#[test]
fn the_jobs_light_is_the_buttons_under_a_film() {
    let pack = greycard_engine::film::use_made_pack();
    let negative = greycard_engine::film::default_negative(&pack).unwrap();
    let paper = greycard_engine::film::default_paper(&pack, &negative).unwrap();
    let mut edit = Edit::default();
    edit.film.enabled = true;
    edit.film.negative = negative;
    edit.film.paper = paper;
    the_same("film", &edit, 0);
    edit.light.exposure = 0.7;
    the_same("film-exposed", &edit, 1);
}

#[test]
fn the_jobs_light_is_the_buttons_with_a_fill() {
    let mut edit = Edit::default();
    edit.retouch.enabled = true;
    edit.retouch.patches = vec![Patch {
        id: 1,
        method: greycard_edit::retouch::Method::Fill,
        points: vec![[0.5, 0.5]],
        radius: 0.2,
        ..Patch::default()
    }];
    matters("fill", &edit);
}

#[test]
fn the_jobs_light_is_the_buttons_with_lens_blur() {
    let mut edit = Edit::default();
    edit.lens_blur.enabled = true;
    edit.lens_blur.amount = 1.0;
    edit.lens_blur.focus = Some(1.0);
    edit.lens_blur.range = 0.0;
    matters("blur", &edit);
}
