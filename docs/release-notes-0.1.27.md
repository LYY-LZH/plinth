## English

Draft release notes for Plinth 0.1.27 (not yet released). This draft covers the 19 merged changes in the range from the release baseline to main e197ef55 (including #298), grouped by user workflow and engine. Technical links point to the merged pull requests.

### Models, library and import

- **First run and storage folders (#324, #292):** the first-run card shows where models are stored and lets you choose another folder with the same path-only checks used in Settings. You can undo a pick to remove the new folder from the known list without deleting any files, or keep it; the library and engine lists reload after a switch. Settings → Storage can remove a non-current known folder after confirmation, never touches its files, and refuses a folder that is in use with `lib_root_in_use`. The demo backend and English/Chinese strings match the real command.
- **Model search (#337, #294):** search results load more items on demand. A failed next page, including a partial page or an outage followed by a permanent error, stays retryable and keeps the transient probe error visible.
- **Mixed model folders (#310):** import preview now gives non-blocking guidance that distinguishes separate model files or folders from one set of shards and its recognised companions. Candidate selection, file placement and import rules are unchanged.
- **Sibling GGUF LoRA and split files (#335):** standalone GGUF LoRA adapters beside a model no longer block base-model import. Split GGUF detection now reads metadata, accepts metadata-only first shards when siblings match, handles downloader-renamed parts and uppercase extensions consistently, and treats clip/mmproj GGUF headers as vision companions. An incomplete weighted split beside a LoRA still keeps the adapter guard; partial imports without a LoRA remain allowed.
- **Launch profiles and model identity (#318, #291):** a launch profile follows the model identity that the library lists, including imports in place and prepared companions such as draft layers, projectors and PLE tables. Companion pairing stays within the selected variant folder, matches the same pack format, and keeps the library's path order. The UI no longer offers launch profiles or a default for selections a start cannot identify; a refusal now names the profile and file, keeps the profile on disk and points to the Models page. Model settings are keyed by full relative path; unambiguous legacy basenames remain supported and shared ambiguous basenames are refused explicitly.
- **Selected files through preparation and launch (#364):** preparation, downloads and launch preserve the exact library row and revision identity, validate split files, and bind explicit projector downloads to the selected source. The selected model files are kept through download, preparation and start.
- **Automatic model sources (#370):** automatic, unversioned model cards and import previews respect source order when Smart Source is off. Explicit choices and existing revision handling are preserved.
- **CLI sparse launch profiles (#354):** `plinth` model launch-profile updates with `--merge` preserve omitted settings and serialize concurrent updates. Case-insensitive profile names and real concurrent CLI contention are covered.

### Preparation, downloads and engines

- **Strata PLE tables (#346, #356):** the selected PLE GGUF is validated against the Strata v0.2.31 table contract and model header; explicit, automatic and multi-source conflicts are refused instead of ignored; the chosen PLE content identity is included in plan approval and start rechecks. Named Strata profiles resolve only their own PLE choice at start. An explicit compatible PLE table can complete a proven missing last Strata split piece for plan/preview without copying or renaming files beside the model; wrong shapes, mixed weights, unproven splits and other engines remain refused. JSON `null` clears a saved PLE choice, a zero PLE width denominator is treated as insufficient proof, and incomplete split cards default to Strata so its PLE controls are reachable.
- **Basalt locked Python environments and library moves (#367):** Basalt verifies the server's locked Python environment before switching and repairs isolated environments separately, matching the doctor's Python rule. Cached official ZIP and stale-download recovery, blocked in-app updates, and CLI import recovery are covered. Library migration now carries `venvs` with repaired environments, seals moves so late writes are not lost, keeps the verified source copy, never rolls back the target, preserves an empty target across cancellation and reports kept backup paths. Errors for blocked folders, failed directory creation/copy and missing project files are precise and never claim files were placed or offer `uv sync` in an unprepared folder. Recovery guidance points to the actual source folder without writing to it; the `manifest:false` safety refusal and legacy support remain.
- **Engine installation and update replacement (#366):** only the final folder move is retried for transient Windows in-use failures; cancellation is honoured before every attempt, while waiting and after a failed attempt, and long paths plus local DOS device paths keep working. An existing engine or component folder is parked under a unique sibling until the replacement commits with no-replace; failure or cancellation restores it, a competing target is never overwritten, and a blocked rollback keeps the parked folder with an error naming its recovery path. Archives are kept until a successful commit so a retry can reuse the verified download. Install targets and Plinth component receipts are guarded, Cloud Files placeholders are distinguished from links, cached archives are budgeted and protected through asset publication, and Linux publication prefers `renameat2(RENAME_NOREPLACE)` with a hard-link fallback.
- **Windows extraction retries and OS errors (#372):** transient Windows extraction failures wait and retry within a bounded window that starts at the first retryable refusal, so normal extraction time no longer consumes the retry budget. Persistent failures retain the real Windows OS error code plus path and operation context instead of being misreported as a permission prompt. Cancellation, byte accounting and old-file protection are preserved.

### Windows hardware discovery and network drives (#298)

- Startup hardware discovery on Windows now lists only local fixed and removable drives and skips mapped network drives, so a disconnected or slow network mapping no longer blocks startup while Windows tries to reconnect or query capacity.
- Explicit library selection remains separate from startup discovery: when you choose a network/SMB library path explicitly, Plinth still checks available space for that already resolved, readable directory, and write-time safeguards remain in force. The selected path is still used as chosen; no automatic conversion, deletion or eviction is performed.
- **Known limitation:** real SMB disconnect/reconnect and explicit network-library capacity behavior were not tested in this preflight; only the code change and unit coverage are recorded.
- **Technical link:** https://github.com/Scorp1o117/plinth/pull/298 (refs https://github.com/Scorp1o117/plinth/issues/296)

### Maintenance and documentation

- **CI actions (#343, #344):** `actions/upload-artifact` and `actions/setup-node` move from v4 to v7 in the Linux packaging workflow. No workflow was triggered by this preflight.
- **Workspace dependencies (#345):** nine workspace dependencies are updated, including `serde`, `serde_json`, `minisign-verify` and `tokio`.
- **Maintenance cadence (#363, #373):** documentation clarifies routine release batching, issue closure on release day, and the real-machine verification exception. Existing repository protections, user data protection, signing/signature verification, three-package checks and release checks remain in force.

### Upgrade notes

- This is a version-preparation draft for 0.1.27 on top of main e197ef55 (including #298); it is not a published release and no artifact, signature or release link is claimed here. The accompanying four-file patch updates only `Cargo.toml`, `Cargo.lock`, `crates/plinth-desktop/tauri.conf.json` and this notes file.
- Basalt libraries that already moved or were repaired keep their isolated Python environments and manifest checks; if a move failed or was cancelled, keep any reported parked/backup folder and the verified source copy until recovery completes. No user files are deleted, moved or evicted automatically.
- Launch profiles and model settings now follow the library-listed model identity and full relative paths. Existing unambiguous legacy basenames keep working; ambiguous shared basenames are refused with an explicit message, and profiles for files not listed by the library remain on disk.
- Engine updates may take longer before reporting a persistent Windows file-in-use failure because retries now run for a bounded window. Old builds, component archives and parked recovery folders are kept until replacement succeeds.
- PLE selections are revalidated in their owning model context. Only an explicit, compatible PLE table can fill a proven missing last Strata split piece; ordinary starts keep their existing approval identity and models without proof stay refused.

### Known limitations (preflight scope)

- The preflight checks ran offline on isolated copies with temporary profiles and synthetic fixtures. Real second physical-volume moves, real SMB disconnect/reconnect, real antivirus/indexer file locks, real engine/model conversion, packaging, signing and installer verification were not performed and are not claimed. In particular for #298, real SMB disconnect/reconnect and explicit network-library capacity behavior were not tested; only the code change and unit coverage are recorded.
- Placement and memory figures are estimates, not measured memory checks; explicit user choices and safety refusals are preserved.
- A pre-existing Chinese punctuation test baseline remains red in `plinth-core`: `zh-CN msg.lib_import_inside` ends with `。`, conflicting with `i18n_catalogs::sentences_end_the_way_each_language_writes_them`. This is recorded as a known test limitation, not fixed in this release-preparation draft.

### Technical links

- #324 (issue #292): https://github.com/Scorp1o117/plinth/pull/324
- #337 (issue #294): https://github.com/Scorp1o117/plinth/pull/337
- #310: https://github.com/Scorp1o117/plinth/pull/310
- #335 (refs #334): https://github.com/Scorp1o117/plinth/pull/335
- #318 (issue #291): https://github.com/Scorp1o117/plinth/pull/318
- #364 (refs #307, #314, #360): https://github.com/Scorp1o117/plinth/pull/364
- #370: https://github.com/Scorp1o117/plinth/pull/370
- #354: https://github.com/Scorp1o117/plinth/pull/354
- #346: https://github.com/Scorp1o117/plinth/pull/346
- #356: https://github.com/Scorp1o117/plinth/pull/356
- #367: https://github.com/Scorp1o117/plinth/pull/367
- #366 (issue #361): https://github.com/Scorp1o117/plinth/pull/366
- #372 (refs #369): https://github.com/Scorp1o117/plinth/pull/372
- #343: https://github.com/Scorp1o117/plinth/pull/343
- #344: https://github.com/Scorp1o117/plinth/pull/344
- #345: https://github.com/Scorp1o117/plinth/pull/345
- #363: https://github.com/Scorp1o117/plinth/pull/363
- #373: https://github.com/Scorp1o117/plinth/pull/373
- #298 (refs #296; merged after #373): https://github.com/Scorp1o117/plinth/pull/298

## 中文

Plinth 0.1.27 版本说明草稿（尚未发布）。本稿覆盖从发布基线到主线 e197ef55 之间的 19 个已合入变更（含 #298），按用户操作和引擎分组。技术链接均指向已合入的 PR。

### 模型、库与导入

- **首次启动与存储文件夹（#324、#292）：** 首次启动卡片会显示模型存放位置，并允许用与设置页相同的仅路径检查另选文件夹。误选后可撤销，将新文件夹从已知列表移除但不删除任何文件，也可保留；切换后模型库与引擎列表会同步刷新。设置 → 存储在确认后可移除一个非当前已知文件夹，不会改动其文件；文件夹正在使用时会以 `lib_root_in_use` 拒绝。演示后端以及英中文字串与真实命令保持一致。
- **模型搜索（#337、#294）：** 搜索结果按需加载更多。下一页失败时（包括只加载了一部分、网络中断后又遇到永久失败），仍可重试，并保留临时探测错误信息。
- **混合模型文件夹（#310）：** 导入预览现在会以非阻塞提示区分多个独立模型文件/文件夹，与一组分片及其已识别配套文件。候选选择、文件放置和导入规则保持不变。
- **同目录 GGUF LoRA 与分片模型（#335）：** 模型旁的独立 GGUF LoRA 适配器不再阻塞基础模型导入。分片 GGUF 识别改为读取元数据，在同组分片匹配时接受仅有元数据的首分片，兼容下载器改名的分片和大小写扩展名，并将 clip/mmproj GGUF 头识别为视觉配套文件。带 LoRA 的不完整加权分片仍保留适配器保护；不带 LoRA 的部分导入仍允许。
- **启动配置与模型身份（#318、#291）：** 启动配置跟随模型库列出的模型身份，包括原地导入模型以及草稿层、投影器、PLE 表等已准备的配套文件。配套关系限定在所选变体/包文件夹内，匹配相同包格式，并保持模型库的路径顺序。对于启动无法识别的选择，界面不再提供启动配置或默认配置；拒绝信息会写明配置名和文件、保留磁盘上的配置，并指向模型页。模型设置按完整相对路径作为键；无歧义的旧版基名继续兼容，共享且有歧义的基名会明确拒绝。
- **准备与启动保留所选文件（#364）：** 准备、下载和启动全程保留精确的模型库行与修订身份，校验分片文件，并将显式投影器下载绑定到所选来源。所选模型文件在下载、准备和启动过程中保持不变。
- **自动模型来源（#370）：** 关闭智能来源时，自动、未指定版本的模型卡片和导入预览尊重来源顺序。显式选择和既有修订处理保持不变。
- **CLI 稀疏启动配置（#354）：** `plinth` 使用 `--merge` 更新模型启动配置时会保留省略的设置，并串行化并发更新。已覆盖配置名大小写不敏感和真实 CLI 并发竞争。

### 准备、下载与引擎

- **Strata PLE 表（#346、#356）：** 所选 PLE GGUF 会按 Strata v0.2.31 表契约和模型头校验；显式、自动和多来源冲突会直接拒绝而不是忽略；所选 PLE 内容身份会计入计划批准和启动复核。命名 Strata 配置在启动时只解析自己的 PLE 选择。显式且兼容的 PLE 表可为已证明缺失末片的 Strata 分片补齐计划/预览，不复制或重命名模型旁文件；形状错误、混合权重、无法证明的分片和其他引擎仍拒绝。JSON `null` 可清除已保存的 PLE 选择，零 PLE 宽度分母视为证明不足，不完整分片卡片默认选择 Strata，使 PLE 控件可达。
- **Basalt 锁定 Python 环境与库迁移（#367）：** Basalt 在切换前校验服务端的锁定 Python 环境，并在隔离环境中修复，与 doctor 的 Python 规则一致。覆盖缓存官方 ZIP 与过期下载恢复、应用内更新被阻塞时的说明以及 CLI 导入恢复。库迁移现在会随已修复环境一起迁移 `venvs`，封存移动过程避免晚写丢失，保留已验证的源副本，不回滚目标，取消时保留空目标，并报告保留的备份路径。对文件夹被占用、目录创建/复制失败和缺少项目文件的错误更精确，不会在未准备好的文件夹中声称文件已放好或建议运行 `uv sync`。恢复指引指向真实源文件夹且不写入源；`manifest:false` 安全拒绝和旧版兼容保持不变。
- **引擎安装与更新替换（#366）：** 仅对最终的文件夹移动在 Windows 短暂占用时重试；每次尝试前、等待中及失败后都响应取消，长路径和本地 DOS 设备路径继续可用。现有引擎或组件文件夹会先停放到唯一的同级目录，直到新文件夹以 no-replace 方式提交；失败或取消会恢复原文件夹，绝不覆盖竞争目标，回滚受阻时保留停放文件夹并在错误中给出恢复路径。归档在提交成功前保留，便于重试复用已验证下载。安装目标和 Plinth 组件回执受保护，Cloud Files 占位符与链接被区分，缓存归档计入预算并在资源发布全程受保护；Linux 发布优先使用 `renameat2(RENAME_NOREPLACE)`，硬链接路径作为兼容回退。
- **Windows 解压重试与系统错误（#372）：** Windows 解压遇到短暂占用时会等待并在有界窗口内重试，窗口从首次可重试拒绝开始计时，正常解压耗时不再消耗重试预算。持续失败会保留真实 Windows 系统错误码以及路径和操作上下文，不再误报为权限提示。取消、字节计数和旧文件保护保持不变。

### Windows 硬件发现与网络驱动器（#298）

- Windows 启动硬件发现现在只列出本地固定磁盘和可移动磁盘，跳过映射的网络驱动器；断线或缓慢的网络映射不再在 Windows 尝试重连或查询容量时阻塞启动。
- 显式选择模型库与启动发现保持分离：当你显式选择网络/SMB 模型库路径时，Plinth 仍对已经解析且可读的目录检查可用空间，写入时的保护也继续有效。所选路径按原样使用；不会自动转换、删除或驱逐文件。
- **已知限制：** 本次预检未实测真实 SMB 断线重连及显式网络库空间检查行为，仅记录代码变更与单元测试覆盖。
- **技术链接：** https://github.com/Scorp1o117/plinth/pull/298 （引用 https://github.com/Scorp1o117/plinth/issues/296）

### 维护与文档

- **CI 动作（#343、#344）：** Linux 打包工作流中的 `actions/upload-artifact` 与 `actions/setup-node` 从 v4 升级到 v7。本次预检未触发任何工作流。
- **工作区依赖（#345）：** 升级 9 个工作区依赖，包括 `serde`、`serde_json`、`minisign-verify` 和 `tokio`。
- **维护节奏（#363、#373）：** 文档澄清例行修订版合批、发版当天关单流程以及实机验证例外。既有仓库保护、用户数据保护、签名/验签、三包核对和发布检查继续有效。

### 升级注意

- 本稿是基于主线 e197ef55（含 #298）的 0.1.27 版本准备草稿，不是已发布版本，不声明任何制品、签名或发布链接。随附的四文件补丁只修改 `Cargo.toml`、`Cargo.lock`、`crates/plinth-desktop/tauri.conf.json` 和本说明文件。
- 已迁移或已修复的 Basalt 库继续保留隔离 Python 环境和 manifest 校验；若移动失败或被取消，请保留报告的停放/备份文件夹和已验证源副本直到恢复完成。不会自动删除、移动或驱逐用户文件。
- 启动配置和模型设置现在跟随模型库列出的模型身份和完整相对路径。既有且无歧义的旧版基名继续可用；共享且有歧义的基名会给出明确拒绝信息，模型库未列出文件的配置仍保留在磁盘上。
- 引擎更新在持续 Windows 文件占用失败前可能耗时更长，因为重试现在运行一个完整的有限窗口。旧版本、组件归档和停放的恢复文件夹会保留到替换成功。
- PLE 选择会在所属模型上下文中重新校验。只有显式且兼容的 PLE 表才能补齐已证明缺失的 Strata 末片；普通启动保持既有批准身份，缺少证明的模型仍被拒绝。

### 已知限制（预检范围）

- 预检在隔离副本、临时 profile 与合成夹具上离线执行。真实第二物理卷移动、真实 SMB 断线重连、真实杀毒/索引器文件占用、真实引擎/模型转换、打包、签名和安装包验证均未执行，也不作相关声明。特别是 #298 的真实 SMB 断线重连与显式网络库容量检查行为未实测，仅记录代码变更与单元测试覆盖。
- 放置和内存数字是估算值，不是实测内存检查；用户显式选择和安全拒绝保持不变。
- `plinth-core` 存在既有中文标点测试基线红项：`zh-CN msg.lib_import_inside` 以 `。` 结尾，与 `i18n_catalogs::sentences_end_the_way_each_language_writes_them` 冲突。本项仅记录为已知测试限制，未在本版本准备草稿中修复。

### 技术链接

- #324（Issue #292）：https://github.com/Scorp1o117/plinth/pull/324
- #337（Issue #294）：https://github.com/Scorp1o117/plinth/pull/337
- #310：https://github.com/Scorp1o117/plinth/pull/310
- #335（引用 #334）：https://github.com/Scorp1o117/plinth/pull/335
- #318（Issue #291）：https://github.com/Scorp1o117/plinth/pull/318
- #364（引用 #307、#314、#360）：https://github.com/Scorp1o117/plinth/pull/364
- #370：https://github.com/Scorp1o117/plinth/pull/370
- #354：https://github.com/Scorp1o117/plinth/pull/354
- #346：https://github.com/Scorp1o117/plinth/pull/346
- #356：https://github.com/Scorp1o117/plinth/pull/356
- #367：https://github.com/Scorp1o117/plinth/pull/367
- #366（Issue #361）：https://github.com/Scorp1o117/plinth/pull/366
- #372（引用 #369）：https://github.com/Scorp1o117/plinth/pull/372
- #343：https://github.com/Scorp1o117/plinth/pull/343
- #344：https://github.com/Scorp1o117/plinth/pull/344
- #345：https://github.com/Scorp1o117/plinth/pull/345
- #363：https://github.com/Scorp1o117/plinth/pull/363
- #373：https://github.com/Scorp1o117/plinth/pull/373
- #298（引用 #296，晚于 #373 合入）：https://github.com/Scorp1o117/plinth/pull/298
