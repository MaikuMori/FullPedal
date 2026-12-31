//! Checking for updates in the background, and installing one when asked.

use std::rc::Rc;
use std::time::Duration;

use fullpedal_update::Manifest;
use fullpedal_update::install::{self, Mode, Prepared};
use gpui_kit::{App, AsyncApp, Entity};
use semver::Version;

use crate::state::AppState;

/// Lets launch settle before the first check.
const FIRST_CHECK: Duration = Duration::from_secs(20);
const CHECK_EVERY: Duration = Duration::from_hours(12);

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Status {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Available,
    /// How far the download has got, from 0 to 1.
    Downloading(f32),
    Installing,
    Failed(String),
}

#[derive(Clone, Debug, Default)]
pub struct Updates {
    pub status: Status,
    /// The newest release, once one newer than this version turns up.
    pub latest: Option<Rc<Manifest>>,
    /// How this copy takes updates, known after the first check.
    pub mode: Option<Mode>,
}

impl Updates {
    pub fn busy(&self) -> bool {
        matches!(
            self.status,
            Status::Checking | Status::Downloading(_) | Status::Installing
        )
    }
}

pub fn current() -> Version {
    env!("CARGO_PKG_VERSION")
        .parse()
        .expect("the package version is semver")
}

/// Clears out an earlier update, then checks soon after launch and twice a day while the
/// setting is on.
pub fn start(state: Entity<AppState>, cx: &mut App) {
    if !fullpedal_update::enabled() {
        return;
    }
    cx.background_executor()
        .spawn(async { install::clean_up() })
        .detach();
    cx.spawn(async move |cx: &mut AsyncApp| {
        cx.background_executor().timer(FIRST_CHECK).await;
        loop {
            if state.read_with(cx, |s, _| s.config.general.check_for_updates) {
                run_check(&state, cx).await;
            }
            cx.background_executor().timer(CHECK_EVERY).await;
        }
    })
    .detach();
}

/// Checks now, as asked from settings.
pub fn check(state: Entity<AppState>, cx: &mut App) {
    cx.spawn(async move |cx: &mut AsyncApp| run_check(&state, cx).await)
        .detach();
}

async fn run_check(state: &Entity<AppState>, cx: &mut AsyncApp) {
    let started = state.update(cx, |s, cx| {
        if s.updates.busy() {
            return false;
        }
        s.updates.status = Status::Checking;
        cx.notify();
        true
    });
    if !started {
        return;
    }
    let result = cx
        .background_executor()
        .spawn(async {
            let latest = fullpedal_update::check(fullpedal_update::MANIFEST_URL, &current())?;
            anyhow::Ok((latest, install::mode()))
        })
        .await;
    state.update(cx, |s, cx| {
        let updates = &mut s.updates;
        match result {
            Ok((latest, mode)) => {
                updates.mode = Some(mode);
                updates.status = if latest.is_some() {
                    Status::Available
                } else {
                    Status::UpToDate
                };
                updates.latest = latest.map(Rc::new);
            }
            Err(e) => {
                eprintln!("fullpedal: checking for updates: {e:#}");
                updates.status = if updates.latest.is_some() {
                    Status::Available
                } else {
                    Status::Failed(e.root_cause().to_string())
                };
            }
        }
        cx.notify();
    });
}

enum Progress {
    Downloaded(f32),
    Done(anyhow::Result<Prepared>),
}

/// Downloads and checks the update, then swaps it in and restarts into it.
pub fn install(state: Entity<AppState>, cx: &mut App) {
    let updates = &state.read(cx).updates;
    if updates.busy() {
        return;
    }
    let Some(latest) = updates.latest.clone() else {
        return;
    };
    let Some(asset) = latest.asset(fullpedal_update::platform()).cloned() else {
        cx.open_url(&latest.url);
        return;
    };
    state.update(cx, |s, cx| {
        s.updates.status = Status::Downloading(0.);
        cx.notify();
    });
    let (tx, rx) = async_channel::unbounded();
    let spawned = std::thread::Builder::new()
        .name("update".into())
        .spawn(move || {
            let mut shown = 0;
            let result = install::download_dir()
                .and_then(|dir| {
                    fullpedal_update::download(&asset, &dir, |done, total| {
                        let percent = done * 100 / total.max(1);
                        if percent != shown {
                            shown = percent;
                            #[allow(clippy::cast_precision_loss)]
                            let _ = tx.try_send(Progress::Downloaded(percent as f32 / 100.));
                        }
                    })
                })
                .and_then(|path| install::prepare(&path));
            let _ = tx.try_send(Progress::Done(result));
        });
    if let Err(e) = spawned {
        fail(&state, &e.into(), cx);
        return;
    }
    cx.spawn(async move |cx: &mut AsyncApp| {
        while let Ok(progress) = rx.recv().await {
            match progress {
                Progress::Downloaded(fraction) => state.update(cx, |s, cx| {
                    s.updates.status = Status::Downloading(fraction);
                    cx.notify();
                }),
                Progress::Done(result) => {
                    cx.update(
                        |cx| match result.and_then(|update| apply(&state, &update, cx)) {
                            Ok(()) => cx.quit(),
                            Err(e) => fail(&state, &e, cx),
                        },
                    );
                    return;
                }
            }
        }
    })
    .detach();
}

fn apply(state: &Entity<AppState>, update: &Prepared, cx: &mut App) -> anyhow::Result<()> {
    state.update(cx, |s, cx| {
        s.updates.status = Status::Installing;
        cx.notify();
    });
    install::apply(update)
}

fn fail(state: &Entity<AppState>, error: &anyhow::Error, cx: &mut App) {
    eprintln!("fullpedal: installing the update: {error:#}");
    state.update(cx, |s, cx| {
        s.updates.status = Status::Failed(error.root_cause().to_string());
        cx.notify();
    });
}
