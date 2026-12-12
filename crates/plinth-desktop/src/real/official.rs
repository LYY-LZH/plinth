//! The desktop entry for the explicit official-folder check of a Basalt release folder (issue #281, follow-up 2).
//!
//! `plinth engine import --engine basalt --verify-official <folder> --release <tag> [--package <zip>] [--yes]` has always
//! been the explicit way to give such a folder its evidence. This module is that same operation from the Engines page,
//! through the same Rust functions ([`BasaltAdapter::official_offer`], [`BasaltAdapter::verify_official_folder`],
//! [`BasaltAdapter::import_official_folder`]) - no command line is run, no trust source is added and no check is relaxed:
//!
//! * The folder is never taken from the window on trust. It has to be one the backend's own read-only scan lists as
//!   "found, not yet usable" (`discover_with_rejected`: no program is started, nothing is fetched).
//! * [`engine_official_offer`] fetches nothing. It answers the release, where the checksum comes from, the package, the
//!   traffic fetching it would cause, and the confirmation block that belongs to exactly that answer.
//! * [`engine_official_verify`] runs only with that confirmation. It scans again, asks the update chain again and compares
//!   the folder, the release, the package, its checksum and the traffic with the confirmed ones; anything that changed is
//!   refused and has to be confirmed again. Only then is the package fetched (unless one on disk is already the trusted
//!   one), checked against the trusted checksum again, and every file of the folder compared with what it unpacks to.
//! * A cancel is honoured until the import itself starts. Nothing is imported when it is honoured.

use super::{
    engupd::make_updater,
    errors::{self, UiErr},
    qeng,
    state::{now_ms, App, TaskCtl},
};
use plinth_core::msg::{Code, Coded};
use plinth_engines::{
    adapter::{Progress, ProgressEvent},
    basalt::{official::OfficialOffer, BasaltAdapter},
    update::ChecksumTrust,
    EngineId, Library as EngLibrary,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    sync::{atomic::Ordering, Arc, Mutex},
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, State};

type A<'a> = State<'a, Arc<App>>;
type R<T> = Result<T, String>;

/// The prefix of the task ids this module registers, so the busy check and the cancel command only ever see their own.
const TASK: &str = "official";

#[derive(Deserialize)]
pub struct OfferReq {
    engine: String,
    root: String,
    #[serde(default)]
    release: Option<String>,
    #[serde(default)]
    package: Option<String>,
}

/// What the window showed and the person confirmed. It is compared with what the run would do *now*.
#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Confirmed {
    folder: String,
    release: String,
    package: String,
    sha256: String,
    download_bytes: u64,
}

#[derive(Deserialize)]
pub struct VerifyReq {
    engine: String,
    root: String,
    #[serde(default)]
    release: Option<String>,
    #[serde(default)]
    package: Option<String>,
    #[serde(default)]
    confirmed: Option<Confirmed>,
}

#[derive(Deserialize)]
pub struct CancelReq {
    task_id: String,
}

/// Only Basalt has official release packages to check a folder against.
fn only_basalt(engine: &str) -> Result<(), UiErr> {
    if engine != EngineId::Basalt.as_str() {
        return Err(errors::ui(
            Code::Unsupported,
            &[("detail", json!("only Basalt has official release packages to check a folder against"))],
            &[],
        ));
    }
    Ok(())
}

/// Whether two spellings name one folder (a short 8.3 path and the long one, a junction and its target).
fn same_dir(a: &Path, b: &Path) -> bool {
    let full = |p: &Path| std::fs::canonicalize(p).map(|c| c.to_string_lossy().to_ascii_lowercase()).unwrap_or_else(|_| p.to_string_lossy().to_ascii_lowercase());
    full(a) == full(b)
}

/// The folder the backend's own read-only scan lists as found but not yet usable. The path the window sent is only
/// used to pick one of those; it is never trusted, and a folder the scan does not list is refused.
fn rejected_folder(app: &App, root: &Path, wanted: &str) -> Result<PathBuf, UiErr> {
    let a = qeng::make_with_scan(app, root, EngineId::Basalt, true)?;
    let (_, rejected) = a.discover_with_rejected();
    rejected
        .into_iter()
        .find(|r| same_dir(&r.root, Path::new(wanted)))
        .map(|r| r.root)
        .ok_or_else(|| errors::ui(Code::EngineFoundNone, &[("engine", json!(EngineId::Basalt.label())), ("path", json!(wanted))], &[]))
}

fn trust_word(t: ChecksumTrust) -> &'static str {
    match t {
        ChecksumTrust::Pinned => "pinned",
        ChecksumTrust::SignedManifest => "signed_manifest",
        ChecksumTrust::GithubOfficial => "github_official",
        ChecksumTrust::MirrorOnly => "mirror_only",
        ChecksumTrust::Missing => "missing",
    }
}

/// The offer as the window shows it. `given` says whether the package is one the person pointed at (the adapter knows
/// the path; the window knows who chose it).
fn offer_json(offer: &OfficialOffer, given: bool) -> Value {
    let folder = offer.folder().display().to_string();
    let package = offer.package_path().display().to_string();
    let sha256 = offer.package_sha256().to_string();
    let download_bytes = offer.download_bytes();
    json!({
        "engine": EngineId::Basalt.as_str(),
        "folder": folder,
        "exe": offer.exe().display().to_string(),
        "release": offer.release(),
        "source": trust_word(offer.trust()),
        "metadata_via": offer.metadata_via(),
        "package": {
            "name": offer.package_name(),
            "size": offer.package_size(),
            "sha256": sha256,
            "path": package,
            "given": given,
            "ready": offer.package_ready(),
        },
        "download_bytes": download_bytes,
        // the same coded sentence the command line prints, for the log and the diagnostics
        "sentence": offer.coded().to_json(),
        "confirm": { "folder": folder, "release": offer.release(), "package": package, "sha256": sha256, "download_bytes": download_bytes },
    })
}

/// The confirmation has to belong to what the run would do now. Anything else - no confirmation at all, or a folder,
/// release, package, checksum or traffic that is not the one that was shown - refuses the run before anything is fetched.
fn check_confirmed(confirmed: Option<&Confirmed>, offer: &Value) -> Result<(), UiErr> {
    let Some(c) = confirmed else {
        return Err(changed("nothing was confirmed"));
    };
    let now = |k: &str| offer[k].as_str().unwrap_or_default().to_string();
    let mut what: Vec<&str> = Vec::new();
    if !same_dir(Path::new(&c.folder), Path::new(&now("folder"))) {
        what.push("the folder");
    }
    if c.release != now("release") {
        what.push("the release");
    }
    if c.package != now("package") {
        what.push("the package");
    }
    if c.sha256 != now("sha256") {
        what.push("the checksum");
    }
    if c.download_bytes != offer["download_bytes"].as_u64().unwrap_or(u64::MAX) {
        what.push("the traffic");
    }
    if what.is_empty() {
        return Ok(());
    }
    Err(changed(&format!("what was confirmed is no longer what this check would do: {}.", what.join(", "))))
}

fn changed(detail: &str) -> UiErr {
    UiErr::new(Coded::new(Code::BasaltOfficialConfirmChanged).with("detail", detail), &[])
}

fn offer_of(app: &App, root: &Path, folder: &Path, release: Option<&str>, package: Option<&Path>) -> Result<(BasaltAdapter, plinth_engines::update::Updater, OfficialOffer), UiErr> {
    let lib = EngLibrary::new(root);
    let adapter = BasaltAdapter::new(lib);
    let updater = make_updater(app, root)?;
    let offer = adapter.official_offer(&updater, folder, release, package).map_err(|e| errors::from_engines(&e))?;
    Ok((adapter, updater, offer))
}

/// Marks the task finished when its future ends, whichever way it ends.
struct DoneOnDrop(Arc<TaskCtl>);
impl Drop for DoneOnDrop {
    fn drop(&mut self) {
        self.0.done.store(true, Ordering::SeqCst);
    }
}

/// Progress and cancel for the run: the window hears every stage and the throttled bytes, and a cancel is the flag the
/// registered task carries (`engine_official_cancel` sets it).
struct Sink {
    handle: Option<AppHandle>,
    task: String,
    ctl: Arc<TaskCtl>,
    stage: Mutex<String>,
    last: Mutex<Instant>,
}

impl Sink {
    fn emit(&self, v: Value) {
        if let Some(h) = &self.handle {
            let _ = h.emit("official://state", v);
        }
    }

    fn stage(&self, stage: &str) {
        *self.stage.lock().unwrap() = stage.to_string();
        *self.last.lock().unwrap() = Instant::now() - Duration::from_secs(1);
        self.emit(json!({ "task_id": self.task, "state": "running", "stage": stage, "pct": Value::Null, "ts_ms": now_ms() }));
    }
}

impl Progress for Sink {
    fn event(&self, ev: ProgressEvent) {
        {
            let mut l = self.last.lock().unwrap();
            let finished = ev.total_bytes.is_some_and(|t| t > 0 && ev.done_bytes >= t);
            if !finished && l.elapsed() < Duration::from_millis(150) {
                return;
            }
            *l = Instant::now();
        }
        let pct = ev.total_bytes.filter(|t| *t > 0).map(|t| (ev.done_bytes as f64 / t as f64).min(1.0));
        let stage = self.stage.lock().unwrap().clone();
        self.emit(json!({ "task_id": self.task, "state": "running", "stage": stage, "pct": pct, "done_bytes": ev.done_bytes, "total_bytes": ev.total_bytes, "ts_ms": now_ms() }));
    }

    fn cancelled(&self) -> bool {
        self.ctl.cancelled.load(Ordering::SeqCst)
    }
}

fn cancelled() -> UiErr {
    UiErr::of(Coded::new(Code::StepCancelled))
}

/// The whole operation, off the async runtime: scan again, ask the chain again, compare with what was confirmed, and
/// only then fetch, check, compare every file and import.
fn run_blocking(app: &Arc<App>, handle: &AppHandle, root: &Path, req: &VerifyReq, sink: &Sink) -> Result<Value, UiErr> {
    let confirmed = req.confirmed.clone();
    sink.stage("lookup");
    let folder = rejected_folder(app, root, &req.root)?;
    let package = req.package.as_ref().map(PathBuf::from);
    let (adapter, updater, offer) = offer_of(app, root, &folder, req.release.as_deref(), package.as_deref())?;
    let shown = offer_json(&offer, package.is_some());
    check_confirmed(confirmed.as_ref(), &shown)?;
    if sink.cancelled() {
        return Err(cancelled());
    }
    sink.stage(if offer.package_ready() { "compare" } else { "fetch" });
    let verified = adapter.verify_official_folder(&updater, &offer, sink).map_err(|e| errors::from_engines(&e))?;
    // the last point at which a cancel still means "nothing is imported"
    if sink.cancelled() {
        return Err(cancelled());
    }
    sink.stage("import");
    let r = adapter.import_official_folder(&verified, sink).map_err(|e| errors::from_engines(&e))?;
    app.log(handle, "info", "engines", format!("Checked {} against the official Basalt {} package and imported it as {}", folder.display(), verified.version(), r.build.root.display()));
    Ok(json!({
        "verified": verified.coded().to_json(),
        "release": verified.version(),
        "folder": folder.display().to_string(),
        "files": r.files,
        "exe_sha256": verified.exe_sha256(),
        "package_sha256": verified.package_sha256(),
        "imported": {
            "engine": EngineId::Basalt.as_str(),
            "version": r.build.build.version,
            "backend": r.build.build.backend.as_str(),
            "root": r.build.root.display().to_string(),
            "mode": format!("{:?}", r.build.mode),
        },
        "missing": r.missing,
        "notes": r.notes,
    }))
}

fn busy(app: &App) -> bool {
    app.tasks.lock().unwrap().iter().any(|(id, c)| id.starts_with(&format!("{TASK}-")) && !c.done.load(Ordering::SeqCst))
}

/// What checking `root` against the official package of `release` would do. **Nothing is fetched here**, and nothing is
/// started: the folder is one the backend's own read-only scan lists, and the answer is the update chain's.
#[tauri::command]
pub async fn engine_official_offer(app: A<'_>, req: OfferReq) -> R<Value> {
    only_basalt(&req.engine).map_err(|u| u.plain())?;
    let root = app.library_root().await;
    let a = app.inner().clone();
    tokio::task::spawn_blocking(move || -> Result<Value, UiErr> {
        let folder = rejected_folder(&a, &root, &req.root)?;
        let package = req.package.as_ref().map(PathBuf::from);
        let (_, _, offer) = offer_of(&a, &root, &folder, req.release.as_deref(), package.as_deref())?;
        Ok(offer_json(&offer, package.is_some()))
    })
    .await
    .map_err(|e| errors::err(Code::InternalError, &[("detail", json!(e.to_string()))]))?
    .map_err(|u| u.plain())
}

/// Runs the check the person confirmed. The confirmation is checked against what the run would do now; nothing is
/// fetched and nothing is imported when it does not match. Answers the task id at once; the run reports on
/// `official://state` (`running`, then `done`, `failed` or `cancelled`).
#[tauri::command]
pub async fn engine_official_verify(handle: AppHandle, app: A<'_>, req: VerifyReq) -> R<Value> {
    only_basalt(&req.engine).map_err(|u| u.plain())?;
    {
        let inst = app.instance.lock().unwrap();
        if inst.state != "stopped" {
            return Err(errors::ui(Code::EngineUpdateNeedsStop, &[("model", json!(inst.name.clone()))], &[]).plain());
        }
    }
    if busy(app.inner()) {
        return Err(errors::err(Code::EngineUpdateBusy, &[]));
    }
    let (task, ctl) = app.register_task(TASK)?;
    let root = app.library_root().await;
    let a = app.inner().clone();
    let t = task.clone();
    tauri::async_runtime::spawn(async move {
        let _done = DoneOnDrop(ctl.clone());
        let sink = Sink { handle: Some(handle.clone()), task: t.clone(), ctl: ctl.clone(), stage: Mutex::new("lookup".into()), last: Mutex::new(Instant::now() - Duration::from_secs(1)) };
        let (a2, r2, h2, s2) = (a.clone(), root.clone(), handle.clone(), Arc::new(sink));
        let out = tokio::task::spawn_blocking(move || run_blocking(&a2, &h2, &r2, &req, s2.as_ref())).await;
        let payload = match out {
            Ok(Ok(result)) => json!({ "task_id": t, "state": "done", "result": result, "ts_ms": now_ms() }),
            Ok(Err(u)) => {
                let state = if ctl.cancelled.load(Ordering::SeqCst) && u.coded.code == Code::StepCancelled { "cancelled" } else { "failed" };
                a.log(&handle, if state == "cancelled" { "info" } else { "warn" }, "engines", format!("The official-folder check did not import anything: {}", u.english()));
                json!({ "task_id": t, "state": state, "error": u.json(), "ts_ms": now_ms() })
            }
            Err(e) => json!({ "task_id": t, "state": "failed", "error": UiErr::of(Coded::new(Code::InternalError).with("detail", e.to_string())).json(), "ts_ms": now_ms() }),
        };
        let _ = handle.emit("official://state", payload);
    });
    Ok(json!({ "task_id": task }))
}

/// Stops a check this module started. It only ever touches its own task ids, and it is honoured until the import itself
/// has started: a run that is already importing finishes and says so.
#[tauri::command]
pub fn engine_official_cancel(app: A<'_>, req: CancelReq) -> R<Value> {
    if !req.task_id.starts_with(&format!("{TASK}-")) {
        return Err(errors::err(Code::InvalidRequest, &[("detail", json!("that task is not an official-folder check"))]));
    }
    let tasks = app.tasks.lock().unwrap();
    match tasks.get(&req.task_id) {
        Some(c) => {
            c.cancelled.store(true, Ordering::SeqCst);
            Ok(json!({ "cancelled": true }))
        }
        None => Ok(json!({ "cancelled": false })),
    }
}

/// Choose the official package already on this PC (a zip). The caller checks it: it is used only when its bytes are the
/// ones the trusted checksum names.
#[tauri::command]
pub async fn pick_official_package(app: AppHandle) -> Option<String> {
    use tauri_plugin_dialog::DialogExt;
    app.dialog()
        .file()
        .set_title(crate::i18n::tr("dialog.pick_official_package", &[]))
        .add_filter(crate::i18n::tr("dialog.zip_filter", &[]), &["zip"])
        .blocking_pick_file()
        .map(|p| p.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown() -> Value {
        json!({
            "folder": r"D:\Plinth\basalt-v0.7.4-windows-x64",
            "release": "v0.7.4",
            "package": r"D:\Plinth\downloads\basalt-v0.7.4-windows-x64.zip",
            "sha256": "ab".repeat(32),
            "download_bytes": 0,
        })
    }

    fn confirmed_of(offer: &Value) -> Confirmed {
        Confirmed {
            folder: offer["folder"].as_str().unwrap().to_string(),
            release: offer["release"].as_str().unwrap().to_string(),
            package: offer["package"].as_str().unwrap().to_string(),
            sha256: offer["sha256"].as_str().unwrap().to_string(),
            download_bytes: offer["download_bytes"].as_u64().unwrap(),
        }
    }

    #[test]
    fn a_confirmation_that_belongs_to_the_offer_is_accepted() {
        let o = shown();
        assert!(check_confirmed(Some(&confirmed_of(&o)), &o).is_ok());
    }

    #[test]
    fn nothing_confirmed_or_anything_that_changed_is_refused() {
        let o = shown();
        let e = check_confirmed(None, &o).unwrap_err();
        assert_eq!(e.coded.code, Code::BasaltOfficialConfirmChanged);
        assert!(e.coded.params["detail"].as_str().unwrap().contains("nothing was confirmed"));
        for (field, change) in [
            ("the release", json!("v0.7.3")),
            ("the package", json!(r"E:\elsewhere\basalt-v0.7.4-windows-x64.zip")),
            ("the checksum", json!("cd".repeat(32))),
        ] {
            let mut now = o.clone();
            now[field_to_key(field)] = change;
            let e = check_confirmed(Some(&confirmed_of(&o)), &now).unwrap_err();
            assert_eq!(e.coded.code, Code::BasaltOfficialConfirmChanged);
            assert!(e.coded.params["detail"].as_str().unwrap().contains(field), "{field}: {}", e.coded.params["detail"]);
        }
        // the traffic: the package on disk stopped being the trusted one, so the run would fetch it
        let mut now = o.clone();
        now["download_bytes"] = json!(123_456_789u64);
        let e = check_confirmed(Some(&confirmed_of(&o)), &now).unwrap_err();
        assert!(e.coded.params["detail"].as_str().unwrap().contains("the traffic"));
        // the folder: another copy
        let mut now = o.clone();
        now["folder"] = json!(r"D:\Plinth\another-copy");
        let e = check_confirmed(Some(&confirmed_of(&o)), &now).unwrap_err();
        assert!(e.coded.params["detail"].as_str().unwrap().contains("the folder"));
        // and a confirmed number that is not a number at all is not equal to anything
        let mut c = confirmed_of(&o);
        c.download_bytes = 5;
        assert!(check_confirmed(Some(&c), &o).is_err());
    }

    fn field_to_key(field: &str) -> &'static str {
        match field {
            "the release" => "release",
            "the package" => "package",
            "the checksum" => "sha256",
            _ => "folder",
        }
    }

    #[test]
    fn only_basalt_is_offered() {
        assert!(only_basalt("basalt").is_ok());
        for other in ["llama_cpp", "strata", "polystrata", ""] {
            assert_eq!(only_basalt(other).unwrap_err().coded.code, Code::Unsupported);
        }
    }

    #[test]
    fn a_cancelled_task_is_the_flag_the_sink_reads() {
        let ctl = Arc::new(TaskCtl::default());
        let sink = Sink { handle: None, task: "official-1".into(), ctl: ctl.clone(), stage: Mutex::new("lookup".into()), last: Mutex::new(Instant::now()) };
        assert!(!sink.cancelled());
        ctl.cancelled.store(true, Ordering::SeqCst);
        assert!(sink.cancelled());
    }
}
