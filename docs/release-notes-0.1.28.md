## English

Plinth 0.1.28 includes one merged change since 0.1.27: #371.

### Strata engine import (#371)

- **Package-shape conflicts:** importing a Strata build whose version and backend match an installed build folder but whose package shape differs (q4-lite versus strata-engine) is now refused with a clear conflict message before anything is written. The installed build, its component references and the source folder stay unchanged. The shape check and the import run under the same per-destination lock, so concurrent imports for one version and backend are serialized.
- **Batch import summaries:** `plinth engine import` continues past an incomplete or conflicting folder in a batch, imports the remaining valid builds, and prints a JSON summary with `imported`, `failed` and, for shape conflicts, `conflicts`. A batch that skips an item exits with status 1; a single-item refusal keeps its error object on stderr. I/O, permission, safety and cancellation errors still stop the command. Non-Unicode paths remain representable in the JSON summary.
- **Desktop reuse of a found build:** a different folder with the same version, backend and shape is refused exactly like a build that existed before the import. A same-file winner (the same folder or a hard link) must still pass its own startup check before it is activated; a failed check keeps the previous activation unchanged. No engine, source folder or component reference is deleted, moved or converted.
- **CLI reference:** `docs/cli-for-agents.md` documents the batch fields and the exit status.

### Upgrade notes

- Plinth 0.1.28 upgrades in place from 0.1.27 on Windows through the built-in updater or by running the 0.1.28 x64 setup. Models, settings, launch profiles and installed engines are kept; no user files are deleted, moved or evicted automatically. Verify the published SHA-256 before running the setup.
- Installed builds and existing engine imports remain valid. A refused import leaves the library, its component references and the source folder untouched.

### Known limitations

- Real SMB disconnect/reconnect, real second physical-volume moves, real antivirus/indexer file locks, real engine/model conversion and real model inference were not tested for this release and are not claimed to pass.
- Placement and memory figures are estimates, not measured memory checks; explicit user choices and safety refusals are preserved.

### Technical link

- #371: https://github.com/Scorp1o117/plinth/pull/371

## 中文

Plinth 0.1.28 包含自 0.1.27 以来的 1 个已合入变更：#371。

### Strata 引擎导入（#371）

- **包形态冲突：** 导入的 Strata 构建若版本和后端与已安装构建文件夹相同、但包形态不同（q4-lite 与 strata-engine），现在会在写入任何内容前以明确的冲突信息拒绝。已安装构建、其组件引用和源文件夹保持不变。形态检查与导入在同一目标锁内执行，因此同一版本后端的并发导入会被串行化。
- **批量导入摘要：** `plinth engine import` 在批量导入中遇到不完整或冲突的文件夹时会继续处理，导入其余有效构建，并输出包含 `imported`、`failed`（形态冲突时另有 `conflicts`）的 JSON 摘要。跳过了条目的批次以状态码 1 退出；单条拒绝仍在 stderr 保留错误对象。I/O、权限、安全和取消错误仍会中止命令。非 Unicode 路径在 JSON 摘要中仍可表示。
- **桌面复用已发现构建：** 与导入前已存在的构建一样，版本、后端和形态相同但位于不同文件夹的构建会被拒绝。同一文件身份的赢家（同一文件夹或硬链接）仍须亲自通过启动检查后才会激活；检查失败时原有激活保持不变。不会删除、移动或转换任何引擎、源文件夹或组件引用。
- **CLI 文档：** `docs/cli-for-agents.md` 已说明批量字段和退出状态。

### 升级说明

- Plinth 0.1.28 可在 Windows 上通过内置更新程序或运行 0.1.28 x64 安装包从 0.1.27 原地升级。模型、设置、启动配置和已安装引擎都会保留；不会自动删除、移动或驱逐任何用户文件。运行安装包前请核对发布的 SHA-256。
- 已安装构建和既有引擎导入保持有效。被拒绝的导入不会改动模型库、其组件引用或源文件夹。

### 已知限制

- 本版本未测试真实 SMB 断线重连、真实第二物理卷迁移、真实杀毒/索引器文件占用、真实引擎/模型转换及真实模型推理，也不宣称这些场景通过。
- 放置与内存数字为估算值，并非实测内存检查；显式用户选择和安全拒绝逻辑保持不变。

### 技术链接

- #371：https://github.com/Scorp1o117/plinth/pull/371
