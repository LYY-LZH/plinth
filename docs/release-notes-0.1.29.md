## English

Plinth 0.1.29 includes eight merged changes since 0.1.28: #379, #381, #350, #378, #383, #385, #387 and #388.

### Basalt startup validation and reusable conversions (#379)

- Plinth now resolves the model and projector inputs and checks the selected Basalt build's locked Python environment before it stops the running instance. A build whose lock is not satisfied is refused before switching, with a message naming the build, the missing or mismatched package and the environment to use.
- The Python interpreter that passed the `uv.lock` check is passed to Basalt's serve launch and kept for retries; Plinth does not search PATH again and does not modify the shared Python environment, the downloaded build folder or an imported release's own `.venv`.
- Existing conversions and explicit build choices are preserved; a matching older build with a reusable vision pack is still selected instead of forcing a new conversion.

### Live search GGUF first-download path (#381)

- A live search result now uses the first-download path (llama.cpp) based on the library state even when the file has no pinned revision. The offline bundled catalog keeps its saved recommendation, explicit engine choices stay, and files already in the library open normally.

### Linux AMD Strata packages and Linux engine folders (#350)

- Strata on Linux now offers AMD HIP packages for RDNA 2, RDNA 3, RDNA 4 and Strix Halo (engine 0.1.83) alongside the CUDA 12/13 packages, selected from the detected AMD family. Radeon PRO V710 is recognized as RDNA 3 and Strix Halo as its own integrated family; Linux PCI IDs map to the same families.
- Linux engine folders are recognized and importable: q4-lite packages, upstream `strata-engine` folders and manifest-verified layouts are checked with their own receipts. CUDA runtime names are checked for the host platform (`libcudart.so.N` on Linux, `cudart64_N.dll` on Windows), including file type and symlink validation; a folder without the required runtime is refused with the reason.
- Physical Linux AMD startup, inference and long-term stability remain unverified; these packages are offered but are not claimed to run on real AMD hardware.

### Unified Strata q4_lite packages and recoverable build records (#378)

- The unified `q4_lite` package layout (`schema_version=2`, `strata-q4-lite` identity, `q4_lite` shape and `features=["strata_on_main"]`) is recognized without changing engine selection or trust policy. Its manifest files and entrypoint are verified, and its logical shape is kept separate from the executable name, so q4-lite versus strata-engine shape conflicts are still refused.
- Build-record updates (engine.json, derived identity, install manifest, capabilities) are journaled and applied as one change; an interrupted repair is completed or rolled back before the next read, verify, import or launch. A failed import leaves the installed build records and files unchanged.
- Manifest-bearing builds are checked against their entrypoint and `min_runtime` when their Control companion is available; legacy builds without a manifest keep their previous behavior.

### Shared build-record locks and protected shared parents (#383, #387)

- Build-record recovery and updates now share a cross-process lock keyed to the build's canonical identity, so different library roots or aliases (junction/symlink) reaching the same build serialize their transactions; legacy lock paths are kept for older callers, and lock paths in one transaction are deduplicated and ordered to avoid self-deadlock.
- Record locks live beside the real build and the journal's writable parent, never inside the engine package and never requiring writes to a protected shared engines parent. A lock that cannot be opened leaves records and the pending journal untouched; deleting or recreating a build does not break the lock.

### Download actions stay stable during progress updates (#385)

- Download progress ticks now patch the percentage, bytes, speed and ETA in place instead of replacing the row, so pause, resume and cancel buttons stay mounted and keep focus while a download runs.
- The list still redraws when the task's context or available actions change, and download history and partials refresh alongside active tasks.

### Saved device selection display (#388)

- The saved device mode and chosen cards now display as saved on the parameters and tuning screens, including explicit CPU and multi-card selections and simulated cards. Saving an unchanged page keeps the original value and format; the preview matches the saved choice.

### Upgrade notes

- Fully exit any running Plinth 0.1.28 (or older) before upgrading, including the tray icon and any background instance. Then update in place on Windows through the built-in updater or by running the 0.1.29 x64 setup. Models, settings, launch profiles and installed engines are kept; no user files are deleted, moved, converted or evicted automatically. Verify the published SHA-256 before running the setup.
- Mixed-version operation and cross-path or cross-channel upgrades are not guaranteed; do not mix components from different Plinth versions, and use one official package and update path.
- The Linux AMD support above has not been verified on physical Linux AMD machines; real-machine startup, inference and long-term stability are not claimed.

### Known limitations

- Real SMB disconnect/reconnect, real second physical-volume moves, real antivirus/indexer file locks, real engine/model conversion and real model inference were not tested for this release and are not claimed to pass.
- Placement and memory figures are estimates, not measured memory checks; explicit user choices and safety refusals are preserved.
- Physical Linux AMD startup, inference and long-term stability were not tested; real-machine Linux GPU behavior is not claimed.

### Technical link

- #379: https://github.com/Scorp1o117/plinth/pull/379
- #381: https://github.com/Scorp1o117/plinth/pull/381
- #350: https://github.com/Scorp1o117/plinth/pull/350
- #378: https://github.com/Scorp1o117/plinth/pull/378
- #383: https://github.com/Scorp1o117/plinth/pull/383
- #385: https://github.com/Scorp1o117/plinth/pull/385
- #387: https://github.com/Scorp1o117/plinth/pull/387
- #388: https://github.com/Scorp1o117/plinth/pull/388

## 中文

Plinth 0.1.29 包含自 0.1.28 以来的 8 个已合入变更：#379、#381、#350、#378、#383、#385、#387 和 #388。

### Basalt 启动前校验与可复用转换（#379）

- Plinth 现在会在停止当前实例之前解析模型与投影器输入，并检查所选 Basalt 构建锁定的 Python 依赖环境。锁文件不满足的构建会在切换前被拒绝，提示会说明构建、缺失或不匹配的包以及应使用的环境。
- 通过 `uv.lock` 校验的 Python 解释器会传给 Basalt 的 serve 启动命令并在重试中保持不变；Plinth 不会重新搜索 PATH，也不会改动共享 Python 环境、已下载的构建目录或导入版本自己的 `.venv`。
- 已有转换和显式构建选择会被保留；匹配旧构建且可复用的视觉包仍会被复用，不会强制重新转换。

### 实时搜索 GGUF 的首次下载路径（#381）

- 实时搜索结果现在即使文件没有固定 revision，也会依据模型库状态选择首次下载路径（llama.cpp）。离线内置目录保留其已保存的推荐，显式引擎选择保持不变，已入库文件照常打开。

### Linux AMD Strata 包与 Linux 引擎文件夹（#350）

- Linux 上的 Strata 除 CUDA 12/13 包外，新增按检测到的 AMD 家族选择的 AMD HIP 包，覆盖 RDNA 2、RDNA 3、RDNA 4 与 Strix Halo（引擎 0.1.83）。Radeon PRO V710 识别为 RDNA 3，Strix Halo 作为独立的集成显卡家族；Linux PCI ID 映射到相同家族。
- Linux 引擎文件夹可被识别和导入：q4-lite 包、上游 `strata-engine` 文件夹和带清单校验的布局都会按其自身回执检查。CUDA 运行时文件名按宿主平台检查（Linux 为 `libcudart.so.N`，Windows 为 `cudart64_N.dll`），并校验文件类型与符号链接；缺少所需运行时的文件夹会带原因被拒绝。
- Linux AMD 实机启动、推理与长期稳定性仍未验证；这些包会提供，但不宣称能在真实 AMD 硬件上运行。

### 统一 Strata q4_lite 包与可恢复的构建记录（#378）

- 统一 `q4_lite` 包布局（`schema_version=2`、`strata-q4-lite` 标识、`q4_lite` 形态、`features=["strata_on_main"]`）现在会被识别，引擎选择与信任策略不变。清单中的文件与入口点会被校验，包的逻辑形态与可执行文件名分开记录，因此 q4-lite 与 strata-engine 的形态冲突仍会被拒绝。
- 构建记录（engine.json、派生标识、安装清单、能力记录）的更新先写日志再作为一次变更应用；中断的修复会在下一次读取、校验、导入或启动前完成或回滚。失败的导入不会改动已安装构建的记录与文件。
- 带清单的构建会在 Control 配套版本可用时校验入口点与 `min_runtime`；没有清单的旧构建保持原有行为。

### 共享构建记录锁与受保护共享父目录（#383、#387）

- 构建记录的恢复与更新现在共用按构建规范身份定位的跨进程锁，因此通过不同模型库根目录或别名（junction/符号链接）访问同一构建的事务会串行；旧调用方的锁路径保留，同一事务内的锁路径会去重并排序以避免自锁。
- 记录锁位于真实构建与日志的可写父目录旁，不会写进引擎包内部，也不要求对受保护的共享 engines 父目录有写权限。锁无法打开时记录与待处理日志保持不变；删除并重建构建不会破坏锁。

### 下载进度更新时操作按钮保持稳定（#385）

- 下载进度刷新现在原地更新百分比、字节数、速度与预计剩余时间，不再整行重绘，因此暂停、继续和取消按钮在下载过程中保持挂载并保留焦点。
- 任务上下文或可用操作变化时列表仍会重绘；下载历史与部分文件会与活动任务一起刷新。

### 已保存设备选择的显示（#388）

- 参数页与调优页现在按已保存的设备模式与所选显卡显示，包括显式 CPU、多卡选择与模拟多卡。保存未改动的页面会保留原值与格式，预览与保存的选择一致。

### 升级说明

- 升级前请完全退出正在运行的 Plinth 0.1.28（或更早版本），包括托盘图标和任何后台实例；然后在 Windows 上通过内置更新程序或运行 0.1.29 x64 安装包原地升级。模型、设置、启动配置和已安装引擎都会保留；不会自动删除、移动、转换或驱逐任何用户文件。运行安装包前请核对发布的 SHA-256。
- 不保证混版运行，也不保证混用不同 Plinth 版本的组件或跨路径、跨渠道升级可用；请勿混用不同版本的组件，并只使用一个官方安装包和更新路径。
- 上述 Linux AMD 支持未在真实 Linux AMD 机器上验证，不宣称实机启动、推理或长期稳定性。

### 已知限制

- 本版本未测试真实 SMB 断线重连、真实第二物理卷迁移、真实杀毒/索引器文件占用、真实引擎/模型转换及真实模型推理，也不宣称这些场景通过。
- 放置与内存数字为估算值，并非实测内存检查；显式用户选择和安全拒绝逻辑保持不变。
- 未测试真实 Linux AMD 实机启动、推理与长期稳定性，不宣称真实机器上的 Linux GPU 行为。

### 技术链接

- #379：https://github.com/Scorp1o117/plinth/pull/379
- #381：https://github.com/Scorp1o117/plinth/pull/381
- #350：https://github.com/Scorp1o117/plinth/pull/350
- #378：https://github.com/Scorp1o117/plinth/pull/378
- #383：https://github.com/Scorp1o117/plinth/pull/383
- #385：https://github.com/Scorp1o117/plinth/pull/385
- #387：https://github.com/Scorp1o117/plinth/pull/387
- #388：https://github.com/Scorp1o117/plinth/pull/388
