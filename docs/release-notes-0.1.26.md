## English

Concurrent model settings saves from different Plinth processes no longer lose updates: each model folder now holds a stable cross-process lock through the full read-modify-write, and a busy lock is refused retryably. Gateway requests preserve explicit client reasoning settings, and Basalt's off-switch handling is narrowed to explicit off asks. llama.cpp placement estimates now account for hybrid attention, separate K/V cache precision and explicit offload settings; these are estimates, not a measured memory check.

[Technical links: #358](https://github.com/Scorp1o117/plinth/pull/358) · [#321](https://github.com/Scorp1o117/plinth/pull/321) · [#320](https://github.com/Scorp1o117/plinth/pull/320)

## 中文

多个 Plinth 进程同时保存模型设置时不再丢失更新：同一模型文件夹的读取、修改和写入全程持有稳定的跨进程锁，锁被占用时会返回可重试的拒绝。网关请求会保留客户端显式设置的思考选项，Basalt 的关闭开关处理收窄为仅响应显式关闭请求。llama.cpp 的放置估算现在会计入混合注意力、分开的 K/V 缓存精度和显式 offload 设置；这些是估算值，不是实测内存检查。

[技术链接：#358](https://github.com/Scorp1o117/plinth/pull/358) · [#321](https://github.com/Scorp1o117/plinth/pull/321) · [#320](https://github.com/Scorp1o117/plinth/pull/320)
