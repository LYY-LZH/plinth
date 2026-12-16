## English

Importing now distinguishes full MTP models from draft companions by GGUF structure, so a draft companion is no longer treated as the main model. When the saved launch engine differs from the selected engine, Plinth prompts to keep the saved configuration or configure the switch; cancelling writes nothing, only an explicit Save writes once, an explicit drafting-off choice is preserved, and dropped values are listed. Flat launch-file errors now show the backend's original reason and the next step instead of an unclear cause. No migration is needed for existing libraries; this release does not claim to resolve #303 or #338 as a whole, and real engine inference and conversion were not tested.

[Technical links: #340](https://github.com/Scorp1o117/plinth/pull/340) · [#341](https://github.com/Scorp1o117/plinth/pull/341) · [#349](https://github.com/Scorp1o117/plinth/pull/349)

## 中文

导入时现按 GGUF 结构区分完整 MTP 模型与 draft 伴生文件，不再把 draft 伴生文件当作主模型。保存的启动引擎与所选引擎不同时，Plinth 会提示保留原配置或进入切换配置；取消不写盘，仅显式保存写入一次，保留用户显式关闭 drafting 的选择，并列出被丢弃的参数项。扁平的启动文件错误现在显示后端的原始原因与下一步，而不再只说原因不明。现有模型库无需迁移；本次发布不宣称已整体解决 #303 或 #338，也未对真实引擎推理或转换进行测试。

[技术链接：#340](https://github.com/Scorp1o117/plinth/pull/340) · [#341](https://github.com/Scorp1o117/plinth/pull/341) · [#349](https://github.com/Scorp1o117/plinth/pull/349)
