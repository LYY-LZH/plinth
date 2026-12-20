//! Resolve only a fresh cache. This path has no converter, free port or
//! component-view writer. The existing preparation workflow owns all three.
use super::*;
use crate::strata::{caps_shim, components, derived, GGUF_TOOLS, TOKENIZER_KIND};
use plinth_core::fingerprint::{read_stamp, Status, STAMP_FILE};

pub(super) fn cached(
    adapter: &StrataAdapter,
    b: &InstalledBuild,
    path: &Path,
    opts: &LaunchOptions,
    approved: &InputIdentity,
) -> Result<Bundle> {
    let lib = adapter.library();
    let native = qwen4::is_strata_native(path);
    let model = if native {
        qwen4::native_model(path)
    } else {
        qwen4::open_gguf_with_ple(path, opts.ple_gguf.as_deref())
    }
    .map_err(detail)?;
    if model.shards.first().map(PathBuf::as_path) != Some(path) {
        return Err("Select the first shard or main pack".into());
    }
    if native && (opts.ple_gguf.is_some() || matches!(opts.mmproj, Some(MmprojChoice::File(_)))) {
        return Err("The native route uses the pack's PLE and vision companions".into());
    }
    let now =
        qwen4::identity_now_with_ple(lib, &model, opts.ple_gguf.as_deref()).map_err(detail)?;
    if !approved.same_inputs(&now) {
        return Err("A current content approval is required for Strata preparation".into());
    }
    // Preserve #399's converter-only structural check. A usable #394 cache
    // (including a non-pinned model) must not be sent through gguf_job.
    let plan = adapter.plan(&model, opts).map_err(detail)?;
    if plan.build != *b || plan.derived.is_some() || plan.extra_disk_bytes != 0 {
        return Err("No matching prepared Strata cache. Prepare explicitly before launch; nothing was converted.".into());
    }
    let (dir, status) = if native {
        let inputs = StrataAdapter::tokenizer_inputs_for(b, Some(&model)).map_err(detail)?;
        derived::lookup(lib, EngineId::Strata, TOKENIZER_KIND, &inputs)
    } else {
        adapter.gguf_status_for(b, &model)
    }
    .map_err(detail)?;
    let Status::Fresh { fingerprint } = status else {
        return Err(derived::status_text(&status));
    };
    inside(&lib.root().join("derived"), &dir)?;
    let stamp = read_stamp(&dir).ok_or("Missing Strata cache stamp")?;
    if stamp.fingerprint != fingerprint
        || stamp.inputs.fingerprint().map_err(detail)? != fingerprint
    {
        return Err("Changed Strata cache stamp".into());
    }
    let mut outputs = Files::new();
    outputs.insert("stamp".into(), dir.join(STAMP_FILE));
    let tokenizer = if native {
        "tokenizer"
    } else {
        "pack/tokenizer"
    };
    let mut has_tokenizer = false;
    let mut has_dense = false;
    for output in stamp.artifacts {
        let p = dir.join(output.path);
        let rel = inside(&dir, &p)?;
        if !p.is_file() || p.metadata().map_err(detail)?.len() != output.size {
            return Err(format!("Changed Strata artifact {rel}"));
        }
        if p.starts_with(dir.join(tokenizer))
            && matches!(
                p.file_name().and_then(|s| s.to_str()),
                Some("vocab.json" | "tokenizer.json")
            )
        {
            has_tokenizer = true;
        } else if rel == "pack/dense.bin" {
            has_dense = true;
        }
        if outputs.insert(format!("output/{rel}"), p).is_some() {
            return Err("Duplicate cache output".into());
        }
    }
    if !has_tokenizer
        || (!native
            && (!has_dense
                || !outputs.contains_key("output/trunk40.gguf")
                || !outputs.contains_key("output/expert-profile.bin")))
    {
        return Err("Incomplete stamped Strata tokenizer, trunk, pack or expert profile".into());
    }
    let tools = control::PyEnv::from_build(b).map_err(detail)?.tools_dir();
    for name in if native {
        &["strata_tokenizer.py"][..]
    } else {
        &GGUF_TOOLS[..]
    } {
        outputs.insert(format!("tools/{name}"), tools.join(name));
    }
    let mut artifacts = Files::from([("tokenizer".into(), dir.join(tokenizer))]);
    if native {
        artifacts.insert("ple".into(), qwen4::native_ple(&model));
    } else {
        for (key, name) in [
            ("trunk", "trunk40.gguf"),
            ("profile", "expert-profile.bin"),
            ("pack", "pack"),
        ] {
            artifacts.insert(key.into(), dir.join(name));
        }
        if let Some(ple) =
            qwen4::gguf_ple_source_with(&model, opts.ple_gguf.as_deref()).map_err(detail)?
        {
            artifacts.insert("ple".into(), ple);
        }
    }
    let pairing = if native {
        super::super::native_pairing(opts.mmproj.as_ref())
    } else {
        crate::vision::resolve(path, opts.mmproj.as_ref())
    };
    if opts.mmproj.is_none() {
        let auto = if native {
            qwen4::native_vision(&model)
        } else {
            pairing.file.clone()
        };
        if let Some(p) = auto {
            artifacts.insert("strata/auto-vision".into(), p);
        }
    }
    let decision = super::super::vision_decision(lib, b, &model, &pairing);
    let pinned = match &plan.options.mmproj {
        Some(MmprojChoice::File(p)) => Some(p.as_path()),
        _ => None,
    };
    control::check_vision_at_prepare(
        pinned,
        caps_shim::vision_section_fatal(&b.build),
        &decision,
        &mut artifacts,
    )
    .map_err(detail)?;
    if !native
        && artifacts
            .get(control::VISION_PROJECTOR)
            .map(PathBuf::as_path)
            != pinned
    {
        return Err("Strata projector changed during planning".into());
    }
    if artifacts.contains_key(control::VISION_PACK) {
        let view = components::view_dir(lib, b);
        let manifest = components::manifest_of(b).ok_or("Missing Strata component manifest")?;
        let active = view
            .join("shapes/q4_lite/engine")
            .join(&b.build.version)
            .join("engine-component.json");
        inside(lib.root(), &active)?;
        if std::fs::read(&active).map_err(detail)? != std::fs::read(manifest).map_err(detail)? {
            return Err("Prepare the matching Control component view first".into());
        }
        outputs.insert("control-view".into(), active);
        artifacts.insert(control::CONTROL_COMPONENTS.into(), view);
        if let Some(name) = caps_shim::native_pack(lib, b, path).family_model_name {
            artifacts.insert(control::CONTROL_FAMILY_NAME.into(), name.into());
        }
    }
    let mut warnings = plan.warnings;
    warnings.push(decision.sentence_with(opts.tuning.vision_gpu.unwrap_or(false)));
    Ok(Bundle {
        model,
        format: if native {
            ModelFormat::StrataPack
        } else {
            ModelFormat::Gguf
        },
        artifacts,
        outputs,
        conversion: Some(fingerprint),
        warnings,
    })
}
