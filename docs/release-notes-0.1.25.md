## English

PolyStrata launch and update diagnostics now show the actual preparation size and the destination's free space, and explain that a tokenizer rebuild can happen when an update restarts a running model or when Prepare is opened, rather than promising an automatic rebuild at the next start. Strata GGUF preparation now identifies a missing conversion helper and suggests using a managed Strata installation or a complete Control folder, while preserving other real I/O errors. #355 isolates GitHub Pages artifacts between workflow retry attempts and affects website deployment only. This release does not claim to fully resolve #327 or #351, and does not claim that real conversion, engine upgrades, or GPU execution were tested, or that a Linux gateway root cause was resolved.

[Technical links: #352](https://github.com/Scorp1o117/plinth/pull/352) · [#330](https://github.com/Scorp1o117/plinth/pull/330) · [#355](https://github.com/Scorp1o117/plinth/pull/355)

## 中文

PolyStrata 的启动与更新诊断现在会显示实际准备大小与转换目标位置的剩余空间，并说明分词器可在更新重启正在运行的模型时或打开“准备”页时重建，而不再承诺下次启动时自动重建。Strata 的 GGUF 准备现在会指出缺失的转换辅助工具，并提示使用托管的 Strata 安装或完整的 Control 文件夹，同时保留其他真实 I/O 错误。#355 仅在 GitHub Pages 工作流重试之间隔离站点制品，只影响网站部署。本次发布不宣称已完整解决 #327 或 #351，也不声称已实测真实转换、引擎升级或 GPU 执行，亦不声称已解决 Linux 网关根因。

[技术链接：#352](https://github.com/Scorp1o117/plinth/pull/352) · [#330](https://github.com/Scorp1o117/plinth/pull/330) · [#355](https://github.com/Scorp1o117/plinth/pull/355)
