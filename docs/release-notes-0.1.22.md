When the command line writes an instance's engine build choice itself while a local service answers on the configured port without routing this library's instances, it now says that a service answers and that the next multi-instance gateway start for this library will load the definition instead of claiming nothing answers; the offline wording, lock ownership, file writes and JSON report schema are unchanged. This only fixes the CLI note and is a follow-up to #313, not a fix for the rest of #313.

[Technical links: #332](https://github.com/Scorp1o117/plinth/pull/332)

On Linux, Strata engine update asset matching now also recognizes the upstream AMD archive aliases `hip-rx6000` (RDNA2) and `hip-rx7900` (RDNA3), without cross-matching families or Windows packages; this does not expand hardware support or change first-time engine installation.

[Technical links: #323](https://github.com/Scorp1o117/plinth/pull/323)

当本地配置端口上已有服务响应、但它不路由本库实例时，命令行在自行写入实例的引擎构建选择后，现在会说明该端口有服务响应，并说明本库下一次多实例网关启动会加载该定义，而不再声称无服务应答；离线文案、锁归属、文件写入和 JSON 报告结构均未改变。本次仅修正命令行提示，是 #313 的后续修正，不表示 #313 的其余问题已解决。

[技术链接：#332](https://github.com/Scorp1o117/plinth/pull/332)

Linux 上，Strata 引擎更新包匹配现也识别上游 AMD 归档别名 `hip-rx6000`（RDNA2）和 `hip-rx7900`（RDNA3），不会跨架构或匹配 Windows 包；本次不扩展硬件支持，也不改变首次安装行为。

[技术链接：#323](https://github.com/Scorp1o117/plinth/pull/323)
