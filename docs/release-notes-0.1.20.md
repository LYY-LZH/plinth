Serving a GGUF-converted model with Strata now passes a prefill chunk of 256 tokens when no `--prefill` value is set, instead of leaving the engine's zero default, so the converted-GGUF server starts with a positive chunk. An explicitly saved value or a `--prefill` in extra arguments is still passed unchanged; native Strata packs, PolyStrata, context settings and PLE options are unchanged. This default does not raise the launch's memory estimate.

[Technical links: #328](https://github.com/Scorp1o117/plinth/pull/328)

使用 Strata 服务由 GGUF 转换的模型时，如果未设置 `--prefill`，现在会传入 256 token 的 prefill 块，而不再沿用引擎的零值默认，使转换后的 GGUF 服务以正数块大小启动。已保存的显式值或额外参数中的 `--prefill` 仍原样生效；原生 Strata 包、PolyStrata、上下文设置和 PLE 选项均未改变。该默认值不会提高启动的内存估算。

[技术链接：#328](https://github.com/Scorp1o117/plinth/pull/328)
