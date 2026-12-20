//! NInfer: a locally supplied native `.ninfer` engine, used in place.
//!
//! NInfer is not downloaded or converted by Plinth. The adapter recognises an existing
//! `ninfer-serve` build (for example `ninfer-serve-120a.exe`, `ninfer-serve-89.exe` or a
//! locally compiled `ninfer-serve.exe`), records it in the library by reference (only
//! `engine.json`, no copy and no hardlinks), and launches the executable in place with a
//! `.ninfer` model. Its own DLLs beside the executable are reused as they are; nothing from
//! another engine is needed.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::adapter::{EngineAdapter, Progress, SideInputs};
use crate::engine_build::{installed_builds, write_referenced, BuildMeta, LinkItem};
use crate::error::{Error, IoContext, Result};
use crate::gguf::GgufFacts;
use crate::hardware::{Devices, GpuVendor, HardwareFacts};
use crate::library::Library;
use crate::supervisor::free_port;
use crate::types::*;

mod discovery;
pub use discovery::{Capabilities, discover_for_build};

const EXE_STEM: &str = "ninfer-serve";

/// The pieces of a NInfer executable name. Official architecture builds carry a suffix such as
/// `120a`; a locally compiled executable is usually just `ninfer-serve.exe`. There is no version
/// resource in the executable, so the name is the only build identity Plinth can read without
/// running it. The architecture is kept separate from the build label so callers can tell a
/// known GPU target from an arbitrary suffix.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ExeName {
    version: String,
    arch: Option<&'static str>,
    arch_label: Option<&'static str>,
}

/// Parses `ninfer-serve-120a.exe`, `ninfer-serve-86.exe`, `ninfer-serve-89.exe`,
/// `ninfer-serve.exe` and variants such as `ninfer-serve-120a-fast.exe`. Backup copies and
/// unrelated executables return `None`.
fn parse_exe_name(file_name: &str) -> Option<ExeName> {
    let lower = file_name.to_ascii_lowercase();
    let stem = lower.strip_suffix(".exe")?;
    if stem != EXE_STEM
        && !stem.starts_with(&format!("{EXE_STEM}-"))
        && !stem.starts_with(&format!("{EXE_STEM}_"))
    {
        return None;
    }
    let backup_markers = ["orig", ".bak", "-bak", "_bak", "backup", ".tmp", "-tmp", "_tmp", "-old", "_old"];
    if backup_markers.iter().any(|marker| lower.contains(marker)) {
        return None;
    }
    let suffix = stem
        .strip_prefix(EXE_STEM)
        .unwrap_or("")
        .trim_matches(|c| c == '-' || c == '_');
    if suffix.is_empty() {
        return Some(ExeName { version: "local".into(), arch: None, arch_label: None });
    }
    let arch = suffix
        .split(|c| c == '-' || c == '_')
        .find_map(|token| match token {
            "86" | "sm86" => Some(("86", "sm_86")),
            "89" | "sm89" => Some(("89", "sm_89")),
            "120a" | "sm120a" => Some(("120a", "sm_120a")),
            _ => None,
        });
    Some(ExeName {
        version: suffix.to_string(),
        arch: arch.map(|(arch, _)| arch),
        arch_label: arch.map(|(_, label)| label),
    })
}

pub struct NinferAdapter {
    library: Library,
    scan_dirs: Vec<(PathBuf, String)>,
}

impl NinferAdapter {
    pub fn new(library: Library) -> Self {
        let mut a = Self { library, scan_dirs: Vec::new() };
        // An explicit override for scripts and tests. The desktop adds its configured scan
        // folders through `with_scan_dir`; no machine-specific path is baked in.
        if let Some(v) = std::env::var_os("PLINTH_NINFER_DIR") {
            for d in std::env::split_paths(&v) {
                a = a.with_scan_dir(d, "PLINTH_NINFER_DIR");
            }
        }
        a
    }

    pub fn library(&self) -> &Library {
        &self.library
    }

    pub fn with_scan_dir(mut self, dir: PathBuf, origin: impl Into<String>) -> Self {
        let origin = origin.into();
        if !self.scan_dirs.iter().any(|(d, _)| d == &dir) {
            self.scan_dirs.push((dir, origin));
        }
        self
    }

    fn search_roots(&self) -> Vec<(PathBuf, String)> {
        let mut roots = self.scan_dirs.clone();
        let lib_engines = self.library.engines_dir(EngineId::Ninfer);
        if lib_engines.is_dir() {
            // Builds already recorded in the library are listed by installed(); do not list
            // them a second time as "found outside".
            return roots;
        }
        // Keep order stable for tests and the UI.
        roots.sort_by(|a, b| a.0.cmp(&b.0));
        roots.dedup_by(|a, b| a.0 == b.0);
        roots
    }

    fn scan(&self) -> Vec<FoundBuild> {
        let mut out = Vec::new();
        for (root, origin) in self.search_roots() {
            if !root.is_dir() {
                continue;
            }
            for exe in find_ninfer_exes(&root, 4) {
                if let Some(f) = found_from_exe(&exe, &origin) {
                    if !out.iter().any(|b: &FoundBuild| same_exe(&b.server_exe, &f.server_exe)) {
                        out.push(f);
                    }
                }
            }
        }
        out.sort_by(|a, b| a.server_exe.cmp(&b.server_exe));
        out
    }
}

fn same_exe(a: &Path, b: &Path) -> bool {
    if a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy()) {
        return true;
    }
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

fn find_ninfer_exes(root: &Path, depth: usize) -> Vec<PathBuf> {
    let mut out = Vec::new();
    fn walk(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_ascii_lowercase();
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                let skip = matches!(name.as_str(), "target" | "node_modules" | "__pycache__");
                if depth > 0 && !name.starts_with('.') && !skip {
                    walk(&p, depth - 1, out);
                }
            } else if ft.is_file() && parse_exe_name(&name).is_some() {
                out.push(p);
            }
        }
    }
    walk(root, depth, &mut out);
    out
}

fn found_from_exe(exe: &Path, origin: &str) -> Option<FoundBuild> {
    let root = exe.parent()?.to_path_buf();
    let file_name = exe.file_name()?.to_string_lossy();
    let parsed = parse_exe_name(&file_name)?;
    let recognition = match (parsed.arch, parsed.arch_label) {
        (Some(_), Some(label)) => format!("NInfer executable found by file name; architecture suffix {label}"),
        _ => "NInfer executable found by file name; no GPU architecture suffix, so Plinth cannot check which GPU it targets".into(),
    };
    Some(FoundBuild {
        engine: EngineId::Ninfer,
        version: parsed.version,
        backend: Backend::Cuda13,
        root: root.clone(),
        server_exe: exe.to_path_buf(),
        commit: None,
        origin: origin.to_string(),
        size_bytes: folder_size(&root),
        components: BTreeMap::new(),
        recognition: Some(recognition),
        missing: Vec::new(),
    })
}

fn folder_size(path: &Path) -> u64 {
    let mut total = 0u64;
    fn walk(dir: &Path, total: &mut u64) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_file() {
                if let Ok(m) = e.metadata() {
                    *total = total.saturating_add(m.len());
                }
            } else if ft.is_dir() {
                walk(&e.path(), total);
            }
        }
    }
    walk(path, &mut total);
    total
}

/// Reads the JSON header stored in a `.ninfer` v3 file. Only the header is read, never the weights.
fn read_header_json(path: &Path) -> Option<serde_json::Value> {
    use std::io::Read;
    let mut f = std::fs::File::open(path).ok()?;
    let mut fixed = [0u8; 32];
    f.read_exact(&mut fixed).ok()?;
    if &fixed[..6] != b"NINFER" {
        return None;
    }
    let len = u64::from_le_bytes(fixed[8..16].try_into().ok()?);
    if len == 0 || len > 64 * 1024 * 1024 {
        return None;
    }
    let mut buf = vec![0u8; len as usize];
    f.read_exact(&mut buf).ok()?;
    serde_json::from_slice(&buf).ok()
}

fn has_component(path: &Path, name: &str) -> bool {
    read_header_json(path)
        .and_then(|v| v.get("components").and_then(|c| c.get(name)).map(|c| !c.is_null()))
        .unwrap_or(false)
}

/// Whether the `.ninfer` file carries the vision tower and the MTP drafter.
pub fn model_components(model: &ModelFiles) -> (bool, bool) {
    let path = model.first();
    (model.facts.declares_vision || has_component(path, "vision"), has_component(path, "mtp"))
}

/// Builds the Plinth model record for a native `.ninfer` file from its header.
pub fn model_files(path: &Path) -> Result<ModelFiles> {
    let meta = std::fs::metadata(path).at(path)?;
    if !meta.is_file() {
        return Err(Error::NotGguf { path: path.to_path_buf(), reason: "it is not a file".into() });
    }
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("model").to_string();
    let mut facts = GgufFacts::default();
    facts.version = 3;
    facts.general_type = Some("model".into());
    if let Some(v) = read_header_json(path) {
        let comps = v.get("components");
        facts.declares_vision = comps.and_then(|c| c.get("vision")).is_some_and(|c| !c.is_null());
        if let Some(cfg) = comps.and_then(|c| c.get("text")).and_then(|t| t.get("config")) {
            facts.architecture = cfg.get("model_type").and_then(|x| x.as_str()).map(str::to_string)
                .or_else(|| cfg.get("architectures").and_then(|a| a.get(0)).and_then(|x| x.as_str()).map(str::to_string));
            facts.context_length = cfg.get("max_position_embeddings").and_then(|x| x.as_u64());
            facts.block_count = cfg.get("num_hidden_layers").and_then(|x| x.as_u64());
            facts.embedding_length = cfg.get("hidden_size").and_then(|x| x.as_u64());
            facts.head_count = cfg.get("num_attention_heads").and_then(|x| x.as_u64());
            facts.head_count_kv = cfg.get("num_key_value_heads").and_then(|x| x.as_u64());
            facts.key_length = cfg.get("head_dim").and_then(|x| x.as_u64());
        }
        facts.name = v.get("metadata").and_then(|m| m.get("name")).and_then(|x| x.as_str()).map(str::to_string);
    } else {
        return Err(Error::NotGguf {
            path: path.to_path_buf(),
            reason: "the file does not start with a NInfer v3 header".into(),
        });
    }
    facts.data_bytes = meta.len().saturating_sub(1024);
    Ok(ModelFiles { name: stem, shards: vec![path.to_path_buf()], total_bytes: meta.len(), facts, companions: Vec::new() })
}

fn preset_values(preset: PresetId, wanted_context: Option<u32>) -> (u32, u32, u32, bool) {
    // (default context, device KV capacity, host KV MiB, keep vision on)
    match preset {
        PresetId::Balanced => (16_384, 16_384, 3_072, true),
        PresetId::LongContext => (32_768, 16_384, 4_096, true),
        PresetId::LowVram => (8_192, 8_192, 2_048, true),
    }
    .pipe_with_context(wanted_context)
}

trait PresetPipe {
    fn pipe_with_context(self, wanted: Option<u32>) -> Self;
}
impl PresetPipe for (u32, u32, u32, bool) {
    fn pipe_with_context(self, wanted: Option<u32>) -> Self {
        let (default_ctx, kv, host, vision) = self;
        let ctx = wanted.unwrap_or(default_ctx).clamp(1024, 262_144);
        let kv = kv.min(ctx).max(1024);
        (ctx, kv, host, vision)
    }
}

fn readme_warning(extra: &[String]) -> Option<String> {
    // NInfer accepts duplicate options and keeps the last; the person's extra arguments come after Plinth's.
    if extra.iter().any(|a| a == "--max-context" || a.starts_with("--max-context=")) {
        Some("Your extra arguments also set --max-context; NInfer keeps the last value, so yours wins over the context shown in the plan.".into())
    } else {
        None
    }
}

impl EngineAdapter for NinferAdapter {
    fn id(&self) -> EngineId {
        EngineId::Ninfer
    }

    fn probe_support(&self, hw: &HardwareFacts) -> Support {
        let nvidia = hw.primary_gpu().is_some_and(|g| g.vendor == GpuVendor::Nvidia);
        if nvidia {
            Support {
                level: SupportLevel::Works,
                reasons: vec!["NInfer runs native .ninfer models on NVIDIA GPUs. Import your existing ninfer-serve build in place; Plinth does not download a second copy.".into()],
                warnings: Vec::new(),
            }
        } else {
            Support {
                level: SupportLevel::Unsupported,
                reasons: vec!["NInfer needs an NVIDIA GPU and the CUDA DLLs that come with its own engine folder.".into()],
                warnings: Vec::new(),
            }
        }
    }

    fn probe_model(&self, model: &ModelFiles, hw: &HardwareFacts) -> Support {
        let ninfer = model.first().extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("ninfer"));
        if !ninfer {
            return Support {
                level: SupportLevel::Unsupported,
                reasons: vec!["NInfer only runs .ninfer native model files; choose a .ninfer model for this engine.".into()],
                warnings: Vec::new(),
            };
        }
        let mut s = self.probe_support(hw);
        if s.level == SupportLevel::Works {
            s.reasons.push(format!("Uses {} in place.", model.first().display()));
        }
        s
    }

    fn discover_existing(&self) -> Vec<FoundBuild> {
        self.scan()
    }

    fn discover_existing_readonly(&self) -> Vec<FoundBuild> {
        self.scan()
    }

    fn recommend_build(&self, _hw: &HardwareFacts) -> Option<BuildRef> {
        // Never download: NInfer is supplied by the person and used in place.
        None
    }

    fn install(&self, _version: &BuildRef, _sink: &dyn Progress) -> Result<InstalledBuild> {
        Err(Error::Unsupported(
            "NInfer is not downloaded by Plinth. Add a folder with your existing NInfer build and import the found executable in place.".into(),
        ))
    }

    fn import(&self, found: &FoundBuild, _sink: &dyn Progress) -> Result<InstalledBuild> {
        if found.engine != EngineId::Ninfer {
            return Err(Error::Unsupported("this build is not a NInfer build".into()));
        }
        if !found.server_exe.is_file() {
            return Err(Error::Io {
                path: found.server_exe.clone(),
                source: std::io::Error::from(std::io::ErrorKind::NotFound),
            });
        }
        let build = BuildRef { engine: EngineId::Ninfer, version: found.version.clone(), backend: found.backend };
        let dest = self.library.build_dir(EngineId::Ninfer, &build.dir_name());
        if let Some(done) = crate::engine_build::installed_from(&dest) {
            if same_exe(&done.server_exe, &found.server_exe) {
                return Ok(done);
            }
        }
        let items = vec![LinkItem { from: found.root.clone(), to: PathBuf::from(".") }];
        let meta = BuildMeta {
            build,
            commit: found.commit.clone(),
            server_exe_rel: PathBuf::from(found.server_exe.file_name().unwrap_or_default()),
            linked_components: Vec::new(),
            external_components: vec![("dir".into(), found.root.clone())],
            library_components: Vec::new(),
            imported_from: found.root.clone(),
        };
        write_referenced(&dest, &meta, &items)
    }

    fn installed(&self) -> Vec<InstalledBuild> {
        installed_builds(&self.library, EngineId::Ninfer)
    }

    fn presets(&self) -> Vec<Preset> {
        vec![
            Preset {
                id: PresetId::Balanced,
                label: "Balanced · 16K + vision".into(),
                summary: "16K context with the MTP speed-up and image input kept on, matching a tuned NInfer setup. Reuses the engine and model where they are.".into(),
            },
            Preset {
                id: PresetId::LongContext,
                label: "Long context · 32K".into(),
                summary: "32K conversation ceiling while keeping the 16K device KV pool and spilling more to pinned host memory.".into(),
            },
            Preset {
                id: PresetId::LowVram,
                label: "Low video memory · 8K".into(),
                summary: "8K context, a smaller KV pool and overlay vision residency to leave more GPU memory for other programs.".into(),
            },
        ]
    }

    fn supports_vision(&self) -> bool {
        true
    }

    fn side_inputs(&self) -> SideInputs {
        // NInfer's vision tower lives inside the .ninfer artifact and is switched on with --vision;
        // it never reads a separate mmproj file or draft model.
        SideInputs::NONE
    }

    fn plan(&self, model: &ModelFiles, opts: &LaunchOptions) -> Result<PrepPlan> {
        check_extra_args_for(EngineId::Ninfer, false, &opts.extra_args).map_err(Error::Unsupported)?;
        if model.shards.len() != 1
            || !model.first().extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("ninfer"))
        {
            return Err(Error::Unsupported(
                "NInfer runs one native .ninfer model file at a time. Choose a .ninfer model for this engine.".into(),
            ));
        }
        let installed = self.installed();
        let build = match &opts.build {
            Some(want) => installed.into_iter().find(|b| &b.build == want),
            None => installed.into_iter().next(),
        }
        .ok_or_else(|| Error::NoBuild { engine: "NInfer".into() })?;
        let mut steps = vec![
            format!("Use the native NInfer model {} in place; nothing is copied or converted.", model.first().display()),
            format!("Start the existing NInfer executable ({}) from its own folder.", build.server_exe.display()),
        ];
        if build.mode == InstallMode::Referenced {
            steps.push("Reuse the NInfer engine folder by reference; only its path is recorded in Plinth.".into());
        }
        let mut warnings = Vec::new();
        if let Some(w) = readme_warning(&opts.extra_args) {
            warnings.push(w);
        }
        if let Some(w) = opts.tuning.ignored_warning(EngineId::Ninfer, false) {
            warnings.push(w);
        }
        let (has_vision, has_mtp) = model_components(model);
        warnings.extend(launch_plan_warnings(&build, opts, has_vision, has_mtp));
        Ok(PrepPlan {
            engine: EngineId::Ninfer,
            model: model.clone(),
            options: opts.clone(),
            build,
            steps,
            extra_disk_bytes: 0,
            warnings,
            derived: None,
            write_cap: None,
            input_identity: None,
            native_pack: None,
        })
    }

    fn prepared_readonly(&self, plan: &PrepPlan) -> Result<Prepared> {
        let model = plan.model.first();
        if !model.is_file() {
            return Err(Error::Io {
                path: model.to_path_buf(),
                source: std::io::Error::from(std::io::ErrorKind::NotFound),
            });
        }
        let port = free_port().map_err(|e| Error::Io { path: PathBuf::from("127.0.0.1"), source: e })?;
        let artifacts: BTreeMap<String, PathBuf> = BTreeMap::new();
        #[derive(serde::Serialize)]
        struct Inputs<'a> {
            engine: &'static str,
            build: &'a BuildRef,
            server_exe: String,
            shards: Vec<(String, u64, u64)>,
            options: &'a LaunchOptions,
        }
        let exe_len = std::fs::metadata(&plan.build.server_exe).at(&plan.build.server_exe)?.len();
        let mut shards = Vec::new();
        for s in &plan.model.shards {
            let m = std::fs::metadata(s).at(s)?;
            let mtime = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
            shards.push((s.to_string_lossy().into_owned(), m.len(), mtime));
        }
        let bytes = serde_json::to_vec(&Inputs {
            engine: "ninfer",
            build: &plan.build.build,
            server_exe: format!("{}:{}", plan.build.server_exe.display(), exe_len),
            shards,
            options: &plan.options,
        })
        .expect("fingerprint inputs serialise");
        let fingerprint = hex::encode(Sha256::digest(bytes));
        Ok(Prepared {
            engine: EngineId::Ninfer,
            model: plan.model.clone(),
            options: plan.options.clone(),
            build: plan.build.clone(),
            port,
            fingerprint,
            artifacts,
        })
    }

    fn prepare(&self, plan: &PrepPlan, _sink: &dyn Progress) -> Result<Prepared> {
        self.prepared_readonly(plan)
    }

    fn launch_spec(&self, prepared: &Prepared, preset: &Preset, _hw: &HardwareFacts) -> LaunchSpec {
        let caps = discover_for_build(&prepared.build, true);
        let (has_vision, has_mtp) = model_components(&prepared.model);
        self.launch_spec_with(&prepared, preset, &caps, has_vision, has_mtp)
    }

    fn launch_spec_preview(&self, prepared: &Prepared, preset: &Preset, _hw: &HardwareFacts) -> LaunchPreview {
        // A preview runs no engine program: it uses the recorded help answer if there is one,
        // and otherwise the baseline flags earlier launches passed.
        let caps = discover_for_build(&prepared.build, false);
        let (has_vision, has_mtp) = model_components(&prepared.model);
        let spec = self.launch_spec_with(prepared, preset, &caps, has_vision, has_mtp);
        let mut probes = Vec::new();
        if !caps.probed {
            probes.push("A real start asks this NInfer build with --help once to see which optional flags it has; this preview uses the baseline flags.".into());
        }
        LaunchPreview { spec, plan: crate::gpuplan::GpuPlan::default(), probes }
    }
}

impl NinferAdapter {
    fn launch_spec_with(
        &self,
        prepared: &Prepared,
        preset: &Preset,
        caps: &Capabilities,
        has_vision: bool,
        has_mtp: bool,
    ) -> LaunchSpec {
        let model = prepared.model.first();
        let alias = prepared.options.alias.clone().unwrap_or_else(|| prepared.model.name.clone());
        let t = &prepared.options.tuning;
        let (ctx, preset_kv, preset_host, _vision) = preset_values(preset.id, prepared.options.context);
        let kv_text = match t.ninfer_kv_capacity {
            Some(ConversationCache::Auto) => "auto".to_string(),
            Some(ConversationCache::Mib(n)) => n.to_string(),
            None => preset_kv.to_string(),
        };
        let numeric_kv = match t.ninfer_kv_capacity {
            Some(ConversationCache::Auto) => None,
            Some(ConversationCache::Mib(n)) => Some(n),
            None => Some(preset_kv),
        };
        let parallel = t.parallel.unwrap_or(1).max(1);
        let ring_explicit = t.ninfer_kv_ring == Some(true)
            || t.ninfer_kv_ring_window.is_some()
            || t.ninfer_kv_ring_retrieve.is_some();
        let ring_auto = caps.kvmem_ring
            && t.ninfer_kv_ring != Some(false)
            && numeric_kv.is_some_and(|kv| kv < ctx)
            && parallel == 1;
        let ring_active = caps.kvmem_ring && t.ninfer_kv_ring != Some(false) && (ring_explicit || ring_auto);

        let mut args: Vec<String> = Vec::new();
        macro_rules! push {
            ($($v:expr),+ $(,)?) => { $( args.push(($v).to_string()); )+ };
        }
        args.push(model.to_string_lossy().into_owned());
        push!("--host", "127.0.0.1");
        push!("--port", prepared.port);
        push!("--model-id", alias);
        push!("--max-context", ctx);

        if let Some(dev) = &t.devices {
            if let Devices::Cards(cards) = dev {
                if cards.len() > 1 && !cfg!(windows) && caps.has("--devices") {
                    let list = cards.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(",");
                    push!("--devices", list);
                } else if let Some(first) = cards.first() {
                    if caps.has("--device") {
                        push!("--device", first);
                    }
                }
            }
        }

        if caps.has("--kv-capacity") {
            push!("--kv-capacity", kv_text);
        }
        let dtype = t.ninfer_kv_dtype.as_deref().map(str::trim).filter(|s| !s.is_empty()).unwrap_or("k8v4");
        let dtype_ok = !caps.probed || caps.kv_dtype_options().iter().any(|o| o.eq_ignore_ascii_case(dtype));
        if caps.has("--kv-dtype") && dtype_ok {
            push!("--kv-dtype", dtype);
        }

        let host_kv = t.ninfer_host_kv_mib.unwrap_or(preset_host);
        if t.ninfer_host_cache_mib.is_some() && caps.has("--host-cache-mib") {
            push!("--host-cache-mib", t.ninfer_host_cache_mib.unwrap_or(0));
        } else if caps.has("--host-kv-mib") {
            push!("--host-kv-mib", host_kv);
        }
        if let Some(v) = t.ninfer_kv_headroom_mib {
            if caps.has("--kv-headroom-mib") {
                push!("--kv-headroom-mib", v);
            }
        }

        let graphs_on = t.ninfer_cuda_graphs.unwrap_or(true);
        if graphs_on {
            if caps.has("--cuda-graph-allowance-mib") {
                push!("--cuda-graph-allowance-mib", t.ninfer_cuda_graph_allowance_mib.unwrap_or(0));
            }
        } else if caps.has("--no-cuda-graph") {
            push!("--no-cuda-graph");
        }

        if caps.has("--prefill-chunk") {
            push!("--prefill-chunk", t.prefill.unwrap_or(1024));
        }

        let spec_on = match t.drafting {
            Some(Drafting::Off) => false,
            Some(Drafting::Mtp) => has_mtp,
            Some(Drafting::Auto) | None => has_mtp,
        };
        let spec_supported = !caps.probed || caps.spec_kind_options().iter().any(|s| s == "mtp");
        if spec_on && caps.has("--spec") && spec_supported {
            push!("--spec", "mtp");
            if caps.has("--draft-tokens") {
                push!("--draft-tokens", t.ninfer_draft_tokens.unwrap_or(1));
            }
            if caps.has("--mtp-attention-window") {
                push!("--mtp-attention-window", t.ninfer_mtp_attention_window.unwrap_or(8));
            }
        }

        let max_tokens = t.ninfer_default_max_tokens.unwrap_or(if preset.id == PresetId::LowVram {
            8192
        } else if preset.id == PresetId::LongContext {
            16384
        } else {
            12288
        });
        if caps.has("--default-max-tokens") {
            push!("--default-max-tokens", max_tokens);
        }
        let effort = t.ninfer_reasoning_effort.as_deref().map(str::trim).filter(|s| !s.is_empty()).unwrap_or("none");
        let effort_ok = !caps.probed || caps.reasoning_effort_options().iter().any(|o| o.eq_ignore_ascii_case(effort));
        if caps.has("--default-reasoning-effort") && effort_ok {
            push!("--default-reasoning-effort", effort);
        }
        if caps.has("--max-concurrency") {
            push!("--max-concurrency", if ring_active { 1 } else { parallel });
        }
        let shared_prefixes = if ring_active { 0 } else { t.ninfer_max_shared_prefixes.unwrap_or(7) };
        if caps.has("--max-shared-prefixes") {
            push!("--max-shared-prefixes", shared_prefixes);
        }
        if caps.has("--presence-penalty") {
            push!("--presence-penalty", decimal_word(t.ninfer_presence_penalty.as_deref(), 0.0));
        }
        if caps.has("--temperature") {
            push!("--temperature", decimal_word(t.ninfer_temperature.as_deref(), 0.8));
        }
        if caps.has("--top-p") {
            push!("--top-p", decimal_word(t.ninfer_top_p.as_deref(), 0.9));
        }
        if caps.has("--top-k") {
            push!("--top-k", t.ninfer_top_k.unwrap_or(20));
        }
        if let Some(v) = t.ninfer_min_p.as_deref() {
            if caps.has("--min-p") {
                push!("--min-p", decimal_word(Some(v), 0.0));
            }
        }
        if t.ninfer_greedy == Some(true) && caps.has("--greedy") {
            push!("--greedy");
        }
        if t.ninfer_structured_output == Some(true) && caps.has("--structured-output") {
            push!("--structured-output");
        }
        if t.ninfer_derive_session_keys.unwrap_or(true) && caps.has("--derive-session-keys") {
            push!("--derive-session-keys");
        }
        let policy = t.ninfer_context_cache_policy.as_deref().map(str::trim).filter(|s| !s.is_empty()).unwrap_or("rolling");
        let policy_ok = !caps.probed || caps.cache_policy_options().iter().any(|o| o.eq_ignore_ascii_case(policy));
        if caps.has("--context-cache-policy") && policy_ok {
            push!("--context-cache-policy", policy);
        }
        let anchors_on = t.ninfer_auto_long_anchors.unwrap_or(true);
        if anchors_on && caps.has("--auto-long-anchors") {
            push!("--auto-long-anchors");
        }
        if anchors_on && caps.has("--long-anchor-spacing") {
            push!("--long-anchor-spacing", t.ninfer_long_anchor_spacing.unwrap_or(0));
        }
        if caps.has("--default-thinking-budget") {
            push!("--default-thinking-budget", t.ninfer_thinking_budget.unwrap_or(600));
        }

        let pictures_off = matches!(prepared.options.mmproj, Some(crate::MmprojChoice::Off));
        let vision_on = !pictures_off && t.ninfer_vision.unwrap_or(has_vision);
        if vision_on && caps.has("--vision") {
            push!("--vision");
            let default_residency = (preset.id == PresetId::LowVram).then_some("overlay");
            let residency = t.ninfer_vision_residency.as_deref().map(str::trim).filter(|s| !s.is_empty()).or(default_residency);
            if let Some(r) = residency {
                if caps.has("--vision-residency") && caps.vision_residency_options().iter().any(|o| o.eq_ignore_ascii_case(r)) {
                    push!("--vision-residency", r);
                }
            }
            if let Some(v) = t.ninfer_vision_max_merged {
                if caps.has("--vision-max-merged") {
                    push!("--vision-max-merged", v);
                }
            }
        }
        if let Some(v) = t.ninfer_media_cache_mib {
            if caps.has("--media-cache-mib") {
                push!("--media-cache-mib", v);
            }
        }

        if let Some(path) = t.ninfer_disk_kv_path.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            if caps.has("--disk-kv-path") {
                push!("--disk-kv-path", path);
                if let Some(gib) = t.ninfer_disk_kv_gib {
                    if caps.has("--disk-kv-gib") {
                        push!("--disk-kv-gib", gib);
                    }
                }
                if t.ninfer_disk_kv_restore == Some(true) && caps.has("--disk-kv-restore") {
                    push!("--disk-kv-restore");
                }
            }
        }

        // Optional KV ring switches are environment variables, not command-line options.
        let mut env: BTreeMap<String, String> = BTreeMap::new();
        if caps.kvmem_ring {
            if caps.host_pageable {
                env.insert("NINFER_HOST_PAGEABLE".into(), "1".into());
            }
            if caps.host_backed_reuse {
                env.insert("NINFER_KV_REUSE_HOSTBACKED".into(), "1".into());
            }
            if caps.ternary_fast {
                env.insert("NINFER_TERNARY_PTQ1_FAST".into(), "1".into());
            }
            if ring_active {
                let window = t.ninfer_kv_ring_window.unwrap_or_else(|| numeric_kv.unwrap_or(ctx.min(16_384)).max(1024));
                env.insert("NINFER_KV_WINDOW".into(), window.to_string());
                if let Some(retrieve) = t.ninfer_kv_ring_retrieve {
                    env.insert("NINFER_KV_RETRIEVE".into(), retrieve.to_string());
                }
                env.insert("NINFER_KV_RING".into(), "1".into());
            }
        }

        // The person's own extra arguments come last: NInfer keeps the last value of a repeated option.
        args.extend(prepared.options.extra_args.iter().cloned());
        LaunchSpec {
            engine: EngineId::Ninfer,
            command: prepared.build.server_exe.clone(),
            args,
            env,
            cwd: prepared.build.bin_dir.clone(),
            endpoint: Endpoint { port: prepared.port, health_path: "/health".into(), alias },
            files: Vec::new(),
        }
    }
}

fn decimal_word(text: Option<&str>, default: f64) -> String {
    let n = text.and_then(|s| s.trim().parse::<f64>().ok()).unwrap_or(default);
    let mut s = format!("{n:.6}");
    while s.contains('.') && s.ends_with('0') {
        s.pop();
    }
    if s.ends_with('.') {
        s.pop();
    }
    if s == "-0" {
        s = "0".into();
    }
    s
}

fn launch_plan_warnings(build: &InstalledBuild, opts: &LaunchOptions, has_vision: bool, has_mtp: bool) -> Vec<String> {
    let caps = discover_for_build(build, false);
    let t = &opts.tuning;
    let mut warnings = Vec::new();
    if matches!(t.devices, Some(Devices::Cpu)) {
        warnings.push("NInfer needs an NVIDIA GPU; the CPU device choice is ignored.".into());
    }
    if let Some(Devices::Cards(cards)) = &t.devices {
        if cards.len() > 1 && cfg!(windows) {
            warnings.push(format!("NInfer takes one --device on Windows; using card {} from the selected list.", cards[0]));
        }
    }
    if t.ninfer_disk_kv_gib.is_some() && t.ninfer_disk_kv_path.is_none() {
        warnings.push("The disk KV size only takes effect together with a disk KV path; fill in the disk KV path too.".into());
    }
    if t.drafting == Some(Drafting::Mtp) && !has_mtp {
        warnings.push("This model has no MTP component, so --spec mtp is not passed.".into());
    }
    if t.ninfer_vision == Some(true) && !has_vision {
        warnings.push("This model has no vision component; --vision is still passed and the engine decides.".into());
    }
    let ring_requested = t.ninfer_kv_ring == Some(true) || t.ninfer_kv_ring_window.is_some() || t.ninfer_kv_ring_retrieve.is_some();
    if ring_requested && t.ninfer_kv_ring != Some(false) {
        if t.parallel.unwrap_or(1) != 1 {
            warnings.push("The optional KV ring requires --max-concurrency 1; the request count is set to 1 while the ring is on.".into());
        }
        if t.ninfer_max_shared_prefixes.is_some_and(|n| n > 0) {
            warnings.push("The optional KV ring requires --max-shared-prefixes 0; the shared-prefix count is set to 0 while the ring is on.".into());
        }
        if caps.probed && !caps.kvmem_ring {
            warnings.push("This NInfer build has no optional KV ring cache; the KV ring settings are not used.".into());
        }
    }
    if caps.probed {
        let mut missing = Vec::new();
        macro_rules! miss {
            ($field:expr, $flag:expr) => {
                if $field.is_some() && !caps.has($flag) && !missing.contains(&$flag) {
                    missing.push($flag);
                }
            };
        }
        miss!(t.ninfer_host_cache_mib, "--host-cache-mib");
        miss!(t.ninfer_kv_headroom_mib, "--kv-headroom-mib");
        miss!(t.ninfer_disk_kv_path, "--disk-kv-path");
        miss!(t.ninfer_disk_kv_gib, "--disk-kv-gib");
        miss!(t.ninfer_disk_kv_restore, "--disk-kv-restore");
        miss!(t.ninfer_vision, "--vision");
        miss!(t.ninfer_vision_residency, "--vision-residency");
        miss!(t.ninfer_vision_max_merged, "--vision-max-merged");
        miss!(t.ninfer_media_cache_mib, "--media-cache-mib");
        miss!(t.ninfer_min_p, "--min-p");
        miss!(t.ninfer_greedy, "--greedy");
        miss!(t.ninfer_structured_output, "--structured-output");
        miss!(t.ninfer_max_shared_prefixes, "--max-shared-prefixes");
        miss!(t.ninfer_derive_session_keys, "--derive-session-keys");
        miss!(t.ninfer_auto_long_anchors, "--auto-long-anchors");
        miss!(t.ninfer_long_anchor_spacing, "--long-anchor-spacing");
        miss!(t.ninfer_draft_tokens, "--draft-tokens");
        miss!(t.ninfer_mtp_attention_window, "--mtp-attention-window");
        if !missing.is_empty() {
            warnings.push(format!("This NInfer build does not list {}; those settings are left out of the launch.", missing.join(", ")));
        }
    }
    warnings
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hardware::Devices;

    fn full_caps(kvmem: bool) -> Capabilities {
        let mut c = Capabilities { probed: true, ..Default::default() };
        for f in [
            "--host", "--port", "--model-id", "--max-context", "--kv-capacity", "--kv-dtype", "--host-kv-mib",
            "--host-cache-mib", "--kv-headroom-mib", "--cuda-graph-allowance-mib", "--no-cuda-graph", "--prefill-chunk",
            "--spec", "--draft-tokens", "--mtp-attention-window", "--default-max-tokens", "--default-reasoning-effort",
            "--max-concurrency", "--max-shared-prefixes", "--presence-penalty", "--temperature", "--top-p", "--top-k",
            "--min-p", "--greedy", "--structured-output", "--derive-session-keys", "--context-cache-policy",
            "--auto-long-anchors", "--long-anchor-spacing", "--default-thinking-budget", "--vision", "--vision-residency",
            "--vision-max-merged", "--media-cache-mib", "--disk-kv-path", "--disk-kv-gib", "--disk-kv-restore",
            "--device", "--devices",
        ] {
            c.flags.insert(f.to_string());
        }
        c.kvmem_ring = kvmem;
        c.host_pageable = kvmem;
        c.host_backed_reuse = kvmem;
        c.ternary_fast = kvmem;
        c
    }

    fn prepared_with(tuning: Tuning, extra: Vec<String>) -> Prepared {
        Prepared {
            engine: EngineId::Ninfer,
            model: ModelFiles {
                name: "Demo".into(),
                shards: vec![PathBuf::from("demo.ninfer")],
                total_bytes: 0,
                facts: GgufFacts::default(),
                companions: Vec::new(),
            },
            options: LaunchOptions { context: Some(4096), tuning, extra_args: extra, ..Default::default() },
            build: InstalledBuild {
                build: BuildRef { engine: EngineId::Ninfer, version: "120a".into(), backend: Backend::Cuda13 },
                root: PathBuf::from("engine-root"),
                bin_dir: PathBuf::from("engine-bin"),
                server_exe: PathBuf::from("engine-bin/ninfer-serve-120a.exe"),
                mode: InstallMode::Referenced,
                commit: None,
                components: BTreeMap::new(),
            },
            port: 1221,
            fingerprint: "x".into(),
            artifacts: BTreeMap::new(),
        }
    }

    fn preset(id: PresetId) -> Preset {
        Preset { id, label: String::new(), summary: String::new() }
    }

    fn value_after(args: &[String], flag: &str) -> Option<String> {
        let i = args.iter().position(|a| a == flag)?;
        args.get(i + 1).cloned()
    }

    #[test]
    fn ninfer_custom_flags_are_written_from_tuning() {
        let tuning = Tuning {
            ninfer_kv_dtype: Some("bf16".into()),
            ninfer_kv_capacity: Some(ConversationCache::Auto),
            ninfer_host_kv_mib: Some(4096),
            ninfer_cuda_graphs: Some(false),
            prefill: Some(2048),
            parallel: Some(2),
            drafting: Some(Drafting::Off),
            ninfer_default_max_tokens: Some(4096),
            ninfer_reasoning_effort: Some("high".into()),
            ninfer_temperature: Some("0.3".into()),
            ninfer_top_p: Some("0.95".into()),
            ninfer_top_k: Some(10),
            ninfer_presence_penalty: Some("1.5".into()),
            ninfer_min_p: Some("0.05".into()),
            ninfer_greedy: Some(true),
            ninfer_structured_output: Some(true),
            ninfer_vision: Some(false),
            ninfer_disk_kv_path: Some("/tmp/ninfer-kv".into()),
            ninfer_disk_kv_gib: Some(16),
            ninfer_disk_kv_restore: Some(true),
            ninfer_derive_session_keys: Some(false),
            ninfer_auto_long_anchors: Some(false),
            ninfer_context_cache_policy: Some("default".into()),
            ninfer_max_shared_prefixes: Some(3),
            devices: Some(Devices::Cards(vec![1])),
            ..Default::default()
        };
        let p = prepared_with(tuning, vec!["--custom".into(), "1".into()]);
        let spec = NinferAdapter::new(Library::new(std::env::temp_dir())).launch_spec_with(&p, &preset(PresetId::Balanced), &full_caps(false), true, true);
        assert_eq!(value_after(&spec.args, "--kv-dtype").as_deref(), Some("bf16"));
        assert_eq!(value_after(&spec.args, "--kv-capacity").as_deref(), Some("auto"));
        assert_eq!(value_after(&spec.args, "--host-kv-mib").as_deref(), Some("4096"));
        assert_eq!(value_after(&spec.args, "--prefill-chunk").as_deref(), Some("2048"));
        assert_eq!(value_after(&spec.args, "--max-concurrency").as_deref(), Some("2"));
        assert_eq!(value_after(&spec.args, "--default-max-tokens").as_deref(), Some("4096"));
        assert_eq!(value_after(&spec.args, "--default-reasoning-effort").as_deref(), Some("high"));
        assert_eq!(value_after(&spec.args, "--temperature").as_deref(), Some("0.3"));
        assert_eq!(value_after(&spec.args, "--top-p").as_deref(), Some("0.95"));
        assert_eq!(value_after(&spec.args, "--top-k").as_deref(), Some("10"));
        assert_eq!(value_after(&spec.args, "--presence-penalty").as_deref(), Some("1.5"));
        assert_eq!(value_after(&spec.args, "--min-p").as_deref(), Some("0.05"));
        assert_eq!(value_after(&spec.args, "--max-shared-prefixes").as_deref(), Some("3"));
        assert_eq!(value_after(&spec.args, "--context-cache-policy").as_deref(), Some("default"));
        assert_eq!(value_after(&spec.args, "--disk-kv-path").as_deref(), Some("/tmp/ninfer-kv"));
        assert_eq!(value_after(&spec.args, "--disk-kv-gib").as_deref(), Some("16"));
        assert_eq!(value_after(&spec.args, "--device").as_deref(), Some("1"));
        assert!(spec.args.iter().any(|a| a == "--no-cuda-graph"));
        assert!(!spec.args.iter().any(|a| a == "--cuda-graph-allowance-mib"));
        assert!(spec.args.iter().any(|a| a == "--greedy"));
        assert!(spec.args.iter().any(|a| a == "--structured-output"));
        assert!(spec.args.iter().any(|a| a == "--disk-kv-restore"));
        assert!(!spec.args.iter().any(|a| a == "--spec"));
        assert!(!spec.args.iter().any(|a| a == "--vision"));
        assert!(!spec.args.iter().any(|a| a == "--derive-session-keys"));
        assert!(!spec.args.iter().any(|a| a == "--auto-long-anchors"));
        assert_eq!(spec.args[spec.args.len() - 2..], ["--custom", "1"]);
        assert!(spec.env.is_empty());
    }

    #[test]
    fn kv_ring_is_only_enabled_when_the_build_carries_it() {
        let tuning = Tuning {
            ninfer_kv_ring: Some(true),
            ninfer_kv_ring_retrieve: Some(8192),
            parallel: Some(2),
            ninfer_max_shared_prefixes: Some(5),
            ..Default::default()
        };
        let p = prepared_with(tuning, Vec::new());
        let adapter = NinferAdapter::new(Library::new(std::env::temp_dir()));
        let spec = adapter.launch_spec_with(&p, &preset(PresetId::Balanced), &full_caps(true), true, true);
        assert_eq!(spec.env.get("NINFER_KV_WINDOW").map(String::as_str), Some("4096"));
        assert_eq!(spec.env.get("NINFER_KV_RETRIEVE").map(String::as_str), Some("8192"));
        assert_eq!(spec.env.get("NINFER_KV_RING").map(String::as_str), Some("1"));
        assert_eq!(spec.env.get("NINFER_HOST_PAGEABLE").map(String::as_str), Some("1"));
        assert_eq!(value_after(&spec.args, "--max-concurrency").as_deref(), Some("1"));
        assert_eq!(value_after(&spec.args, "--max-shared-prefixes").as_deref(), Some("0"));

        let plain = adapter.launch_spec_with(&p, &preset(PresetId::Balanced), &full_caps(false), true, true);
        assert!(!plain.env.contains_key("NINFER_KV_WINDOW"));
        assert_eq!(value_after(&plain.args, "--max-shared-prefixes").as_deref(), Some("5"));
    }

    #[test]
    fn flags_absent_from_the_build_help_are_left_out() {
        let mut caps = Capabilities { probed: true, ..Default::default() };
        for f in ["--host", "--port", "--model-id", "--max-context", "--kv-capacity", "--host-kv-mib"] {
            caps.flags.insert(f.to_string());
        }
        let tuning = Tuning {
            ninfer_disk_kv_path: Some("/tmp/ninfer-kv".into()),
            ninfer_disk_kv_gib: Some(16),
            ninfer_cuda_graphs: Some(true),
            ninfer_vision: Some(true),
            ..Default::default()
        };
        let p = prepared_with(tuning, Vec::new());
        let spec = NinferAdapter::new(Library::new(std::env::temp_dir())).launch_spec_with(&p, &preset(PresetId::Balanced), &caps, true, true);
        assert!(!spec.args.iter().any(|a| a == "--disk-kv-path"));
        assert!(!spec.args.iter().any(|a| a == "--cuda-graph-allowance-mib"));
        assert!(!spec.args.iter().any(|a| a == "--vision"));
        assert!(spec.args.contains(&"--max-context".to_string()));
    }

    #[test]
    fn parses_supported_ninfer_executable_names() {
        let names = [
            ("ninfer-serve-86.exe", "86", Some("86")),
            ("ninfer-serve-89.exe", "89", Some("89")),
            ("ninfer-serve-120a.exe", "120a", Some("120a")),
            ("NInfer-Serve-SM120A.EXE", "sm120a", Some("120a")),
            ("ninfer-serve-120a-fast.exe", "120a-fast", Some("120a")),
            ("ninfer-serve.exe", "local", None),
        ];
        for (name, version, arch) in names {
            let parsed = parse_exe_name(name).unwrap_or_else(|| panic!("{name} was not recognised"));
            assert_eq!(parsed.version, version, "{name}");
            assert_eq!(parsed.arch, arch, "{name}");
        }
    }

    #[test]
    fn rejects_non_ninfer_and_backup_executables() {
        for name in [
            "ninfer.exe",
            "ninfer-server.exe",
            "ninfer-serve-120a-orig.exe",
            "ninfer-serve-120a.exe.bak",
            "ninfer-serve-120a-backup.exe",
            "ninfer-serve-120a.tmp",
            "other-serve.exe",
        ] {
            assert!(parse_exe_name(name).is_none(), "{name} should not be accepted");
        }
    }

    #[test]
    fn finds_plain_and_architecture_builds_and_skips_backups() {
        let dir = tempfile::tempdir().unwrap();
        let engine = dir.path().join("engine");
        std::fs::create_dir_all(&engine).unwrap();
        std::fs::write(engine.join("ninfer-serve-120a.exe"), b"x").unwrap();
        std::fs::write(engine.join("ninfer-serve-120a-orig.exe"), b"x").unwrap();
        std::fs::write(engine.join("ninfer-serve.exe"), b"x").unwrap();
        std::fs::write(engine.join("ninfer-serve-89.exe"), b"x").unwrap();
        let exes = find_ninfer_exes(dir.path(), 4);
        let mut names: Vec<String> = exes.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        names.sort();
        assert_eq!(names, ["ninfer-serve-120a.exe", "ninfer-serve-89.exe", "ninfer-serve.exe"]);
        let plain = found_from_exe(&engine.join("ninfer-serve.exe"), "test").unwrap();
        assert_eq!(plain.version, "local");
        let arch = found_from_exe(&engine.join("ninfer-serve-120a.exe"), "test").unwrap();
        assert_eq!(arch.version, "120a");
        assert!(arch.recognition.unwrap().contains("sm_120a"));
    }
}