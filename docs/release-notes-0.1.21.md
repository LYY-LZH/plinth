When a Strata server refuses to start because required startup arguments are missing, Plinth now shows the engine's `strata serve: needs --spec T and --prefill CHUNK` refusal line from `strata.log` as the startup error, while keeping the wrapper's exit reason. Only this recognized line is added; unrelated contents of the separate child log are not included, and other engine error reporting and launch arguments are unchanged. This does not add the missing conversion toolkit or resolve the rest of #327.

[Technical links: #329](https://github.com/Scorp1o117/plinth/pull/329)

当 Strata 服务因缺少必需启动参数而拒绝启动时，Plinth 现在会把 `strata.log` 中引擎的 `strata serve: needs --spec T and --prefill CHUNK` 拒绝行作为启动错误显示，同时保留包装进程的退出原因。只追加这条已识别的拒绝行，不包含独立子日志的其他内容；其他引擎错误展示和启动参数均未改变。本次不补充缺失的转换工具，也不表示 #327 的其余问题已解决。

[技术链接：#329](https://github.com/Scorp1o117/plinth/pull/329)
