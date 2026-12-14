## What changed

- PolyStrata can move experts between RAM and the GPU while running. For these models, the memory estimate now shows a reference and flags uncertainty. A low estimate of available memory no longer forces a CPU launch. Actual usage depends on the engine.
- You can try unlisted architectures and models with missing estimates. The desktop shows warnings and keeps launch controls available. File integrity and required components are still checked.
- Explicit Strata and PolyStrata cache, context and reserve options take priority. Strata can request vision with a renamed model or unknown hardware support. Basalt no longer uses a version allowlist for explicit MTP requests.
- Engine lists show the active build. With an instance stopped, use `plinth instance engine default --follow-active` to follow updates, or `plinth instance engine default --build <installed-build>` to pin a build. Replace `default` with your alias.

**Upgrading** — Existing pins are preserved. If a pinned build has been removed, choose an installed build or follow active. The instance registry still launches llama.cpp only. Use the normal launch path for PolyStrata. A memory estimate cannot guarantee a particular context length.

## 本次更新

- PolyStrata 会在运行中动态调整驻留显存的专家。此类模型现在显示参考用量和估算的不确定性。显存估算不足时，Plinth 不再强制切到 CPU，实际占用由引擎决定。
- 架构未收录、缺少估算时也能选模型并尝试启动。桌面端会提示风险，仍会检查文件完整性和必需的组件。
- 优先采用用户明确填写的 Strata、PolyStrata 缓存、上下文和显存预留参数。模型改名或硬件支持情况未知时，Strata 也能尝试看图。手动开启 Basalt MTP 不再受版本白名单限制。
- 引擎列表会显示当前启用的构建。停止实例后，运行 `plinth instance engine default --follow-active` 跟随引擎更新，或用 `plinth instance engine default --build <已安装的构建名>` 固定版本。请将 `default` 换成你的实例名。

**升级说明**　原有版本锁定会保留。如果锁定的构建已被移除，请重新选择或改为跟随更新。实例注册表目前只支持启动 llama.cpp，PolyStrata 请走常规启动入口。显存估算不能保证某个上下文长度一定能跑。

[CLI guide / 命令指南](https://github.com/Scorp1o117/plinth/blob/v0.1.15/docs/cli-for-agents.md) · [Instance guide / 实例指南](https://github.com/Scorp1o117/plinth/blob/v0.1.15/docs/instances-v1.md)
