First-time llama.cpp installs in the desktop app now use the proxy configured in Settings and the same per-source time limits as engine updates. Each source gets one bounded attempt, so a blocked or unresponsive mirror is skipped sooner before the next source is tried. Existing installations and manual engine import are unchanged.

[Technical links: #317](https://github.com/Scorp1o117/plinth/pull/317)

桌面应用首次安装 llama.cpp 时，现在会使用设置中配置的代理，并采用与引擎更新相同的单源超时设置。每个来源只做一次有界尝试，因此被阻断或无响应的镜像会更早被跳过并尝试下一个来源。已有安装与手动导入引擎的行为不变。

[技术链接：#317](https://github.com/Scorp1o117/plinth/pull/317)
