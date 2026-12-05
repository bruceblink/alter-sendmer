# 桌面功能验收记录

## 1. 记录用途与当前结论

**当前归档结论：`pending`。本文尚未声明本轮桌面功能全部通过。**

本文是现有桌面功能的验收台账，不是新的开发计划。[MAINLINE.md](MAINLINE.md) 仍是唯一主线设计与开发计划。视觉细节、原型截图和差异处理记录在 [design-qa.md](../design-qa.md)。本表把功能、测试入口和运行证据对应起来，供执行后逐项回填。

本轮范围包括发送、接收、票据、停止与重试、配置、缓存、历史、诊断、系统集成、桌面外观、安装和更新。附近设备发现、PAKE、浏览器接收及移动端属于主线后续范围，不列为本轮缺陷。原型中的暂停/继续演示也不构成 sendmer 当前公开接口已经提供该能力的证据。

### 候选与环境

| 字段 | 本轮记录 |
| --- | --- |
| 关联 PR | [PR #4](https://github.com/bruceblink/alter-sendmer/pull/4) |
| PR 初始提交 | `1e3697586c6bba2af21ed99f1f270eace0ad0465`；仅用于识别本轮起点 |
| 最终验收提交 | `pending`：填写实际执行的完整 SHA；后续补丁不得沿用初始提交的结论 |
| 源码树与未提交改动 | `pending`：记录 tree SHA、`source_changes`，必要时保存补丁及 SHA-256 |
| 二进制与依赖 | `pending`：各平台二进制 SHA-256、`Cargo.lock` SHA-256、Rust 版本、编译目标、features |
| 操作系统与显示环境 | `pending`：OS/runner 版本、架构、GPU/软件渲染器、窗口系统、像素倍率、字体倍率、可用字体 |
| 测试配置 | 独立 sender/receiver profile；实际 locale、theme、relay 与缓存设置由报告回填 |
| 执行时间与复核人 | `pending`：机器时间保留 UTC；人工记录注明时区 |
| CI run / attempt / job | `pending`：各平台分别填写链接，保留失败和重跑记录 |

初始提交、工作树补丁、最终提交是不同证据对象。历史 PR #3 的截图、83 项测试及旧弱网报告只作历史参照，不能直接填入本候选的通过栏。

### 2026-12-05 本地 macOS 验证

本轮使用 macOS 27.2.1（26B131）、Apple Silicon 和 Rust stable 1.100.1。测试应用使用独立配置目录。窗口启动参数为发送端 1024×720、接收端 760×560。这两个数值是逻辑尺寸，客户区像素仍待实测。

| 源码版本 | 已验证的场景 | 结果 |
| --- | --- | --- |
| `c7534f9` | 用真实窗口打开自动复制、保存设置、退出并重新启动 | 界面显示保存成功，配置文件中的 `auto_copy_ticket` 为 `true`，重启后开关仍为开启。回归测试确认保存时替换整个设置文件，并检查替换失败后的临时文件清理。 |
| `0b558cf` | 英文深色窗口的工作区、活动记录与设置导航 | 原先被省略的工作区和设置标签完整换行。三页可切换。 |
| `154096e` | 两个真实窗口通过系统文件选择器选择源文件、保存和导入票据，并在关闭 Relay 的条件下同机传输 | 源文件与接收文件各 524,288 字节，SHA-256 均为 `09e4f8bd5277ff8e9f7cbc0b4ed15ba068b75abd976b56cfe54cddefb2c13a5d`。两端均保存 `completed` 历史记录，记录的大小与文件一致。临时票据已清理。 |
| `e04e5de` | 真实窗口的工作区无障碍分组和活动页导航 | macOS 无障碍树可定位 `app-shell`，其内部控件仍可单独访问。Rust 格式、源文件大小、全目标检查、严格 Clippy、105 项测试及调试构建通过。 |

历史大小修复前，同机传输的输出为 262,144 字节，接收历史记录为 262,239 字节。修复后，完成记录使用导出的文件大小。`154096e` 对应本地二进制 SHA-256 为 `e8934af1579cf5b7a7ec1fd2e8c0b9605c9c3c114696b8a8b4d57c1c1c8f6f8a`。`e04e5de` 对应二进制 SHA-256 为 `47b831c6c7cdb2177aa7a4294759c0f2f16b59dd34e9e354ecfff49ea50589e9`。调试构建仍出现基线已有的 macOS `__eh_frame` 链接警告。

首次命令行探针在等待可见窗口时超时。后续复验发现，macOS 可能先公布窗框，再公布工作区的无障碍节点。探针现在在同一启动时限内重新读取工作区和同进程的窗口边界。使用同一二进制复验时，两个新实例的客户区分别实测为 1024×720 和 760×560 macOS 逻辑点，两个实例均正常退出。部分启动仍会在出现可见窗口前超时。

同一二进制的设置页生成了包含 `sendmer=0.13.0` 的诊断摘要。通过 macOS 系统选择器选定临时目录后，程序写入 420 字节的报告。报告内容与此前读取的界面摘要一致，SHA-256 为 `8e1eb9f217b074b32206309e2812205c94f7940fb5c10aeff05ef37f4ff61285`。选择目录后，操作工具回读窗口超时，保存成功提示尚待复验。

客户区截图的像素测量和原型逐像素比较仍待验证。macOS 十二项完整流程、Windows 和 Linux 原生复验、安装包和应用内更新仍待验收。

### 状态含义

| 状态 | 使用条件 |
| --- | --- |
| `pending` | 当前台账尚未归档该候选的执行结论；可能仍排队、运行中，或等待核对原始报告 |
| `not_executed` | 本候选尚未实际执行该项；当前脚本没有覆盖时也使用此状态，并注明缺口 |
| `passed` | 对应平台、候选和场景实际执行，断言通过，原始证据已核对 |
| `failed` | 实际执行出现失败断言、错误退出、缺失必要证据或不可接受的结果 |
| `blocked` | 前置条件未满足，场景未能执行；写明具体前置失败或环境限制 |

源码中存在测试、静态审查无发现、成功编译、截图非空白和 CI job 绿色，分别只证明其明确范围。取消、超时、中断和缺失报告不能填写 `passed`。本骨架中的 `pending` 是待回填标记，不是对远端 CI 最新状态的推断。

## 2. 宿主、组件与适配器证据索引

下表列出现有测试入口。**本候选的执行状态均为 `pending`，应从第 5 节对应平台的 Tests 日志回填。** 测试数量以完整日志为准，不固定沿用历史数量。

| 编号 | 现有入口与关键测试 | 可证明的范围；不能替代的范围 |
| --- | --- | --- |
| U01 | [nsh_ui_tests.rs](../src/nsh_ui_tests.rs)：`real_component_mount_requests_state_and_delivers_host_actions`、`busy_controls_block_new_work_but_stop_targets_the_active_role`、`structured_transfer_result_and_history_replace_idle_and_stale_progress` | 真实 NSH engine 组件挂载、命令、忙碌守卫、角色与结构化状态；不证明 OS 控件、原生像素或真实传输 |
| U02 | [nsh_ui_helpers.rs](../src/nsh_ui_helpers.rs)、[nsh_bridge.rs](../src/nsh_bridge.rs)、[nsh_ui_tests.rs](../src/nsh_ui_tests.rs)：输入请求确认、旧快照不覆盖新编辑、拒绝输入恢复、发送票据与接收输入分离 | 桥接和草稿状态；不证明 IME、系统剪贴板或平台编辑控件的完整行为 |
| U03 | [app_nsh_tests.rs](../src/app_nsh_tests.rs)、[app_event_order.rs](../src/app_event_order.rs)：`either_active_role_and_pending_cleanup_lock_resource_changes`、`editing_a_finished_receive_clears_the_next_attempts_visible_progress`、`a_new_attempt_clears_stale_progress_before_preflight_can_fail`、`receive_result_before_queued_events_keeps_the_settled_phase`、`sender_ready_before_started_keeps_the_ready_control_state` | 资源守卫、进度重置与乱序事件终态屏障；不证明真实准备中退出及 OS 资源释放 |
| U04 | [app_tests.rs](../src/app_tests.rs)、[app_ticket_file.rs](../src/app_ticket_file.rs)：字节上限、非 BMP UTF-16 范围、`import_limit_counts_utf8_bytes_instead_of_characters`、BOM/UTF-8/空文件/超限/非普通文件拒绝 | 输入与文件读取规则；不证明原生文件选择器、异步导入期间的真实编辑交错 |
| U05 | [app_nsh_preferences.rs](../src/app_nsh_preferences.rs)、[app_persistence.rs](../src/app_persistence.rs)、[app_profile.rs](../src/app_profile.rs)、[startup_options.rs](../src/startup_options.rs) | 枚举校验、旧配置兼容、auto-copy 默认关闭和持久化、显式保存错误、profile 隔离、窗口尺寸边界；不证明平台控件和运行中的内核限额效果 |
| U06 | [app_tests.rs](../src/app_tests.rs)、[app_nsh_tests.rs](../src/app_nsh_tests.rs)：历史脱敏/迁移、UTC 时间、取消不宣称成功、诊断安全字段和不覆盖导出 | 数据与显示投影规则；不证明文件管理器或真实导出对话框 |
| U07 | [transfer_tests.rs](../src/transfer_tests.rs)：`adapter_transfers_a_file_and_forwards_transfer_events`、`adapter_transfers_manifest_directory_with_empty_child`、`adapter_forwards_pre_cancelled_receive_and_cleans_staging`、三个配置映射测试 | 独立进程中的真实 adapter/core 传输、事件、预取消与选项映射；不经过原生桌面操作，不证明中途取消后跨进程缓存复用 |
| U08 | [updater_tests.rs](../src/updater_tests.rs)：当前/旧版/空响应、平台选择、坏 manifest、检查超时后重试、下载超时、篡改 payload/签名拒绝 | 测试专用 loopback 服务与公钥；验签拒绝必须是 `Minisign` 错误。检查阶段网络断开不能算验签通过。合法测试 payload 只下载验签，不安装当前程序 |
| U09 | [locale.rs](../src/locale.rs)、[nsh_ui_tests.rs](../src/nsh_ui_tests.rs)：21 locale 文案与最小宽度组件布局 | catalog 和近似文字引擎布局；不证明 21 种语言的系统输入、真实字体、RTL、搜索和原生重启路径 |

## 3. 原生功能脚本的十二个用例

入口：[test-desktop-native.py](../scripts/test-desktop-native.py)。Windows 使用 UI Automation，Linux 使用 AT-SPI。脚本启动两个独立 GUI 进程，通过系统选择器和真实剪贴板操作，不向宿主注入传输状态。Linux 包装器把结果放在指定目录的 `results/` 下。

| 编号 / report case 名称 | 脚本实际断言 | Windows | Linux | macOS |
| --- | --- | --- | --- | --- |
| N01 `native-startup-and-client-sizes` | 两个独立进程；1024×720、760×560 实测客户区及截图 | `pending` | `pending` | `not_executed` |
| N02 `settings-and-restart-persistence` | 原生修改开关/枚举/上传值并保存；英语→法语、深色→浅色；配置落盘及同 profile 重启恢复部分关键控件 | `pending` | `pending` | `not_executed` |
| N03 `file-send-receive-and-error-recovery` | 文件选择器；真实缺失源错误后恢复并重新选择；auto-copy 开启、手动复制、保存票据、接收目录选择、粘贴、真实单文件传输及 SHA-256 | `pending` | `pending` | `not_executed` |
| N04 `tm1-directory-and-ticket-file-import` | 关闭 auto-copy 后剪贴板保持；真实目录和票据文件选择器；TM1 接收；文件全集、空文件、空子目录、各文件大小/SHA-256 和时间戳 | `pending` | `pending` | `not_executed` |
| N05 `real-progress-cancel-and-retry` | 观测 0%～100% 之间的真实进度后停止；停止收尾后不存在成功导出；显示 stopped 并启用 Try again；同进程重试后 SHA-256 | `pending` | `pending` | `not_executed` |
| N06 `history-restart-and-confirmed-clear` | 真实完成/取消记录、无完整 ticket/测试绝对路径；重启后记录可见；取消清理不删除；确认后持久历史和 UI 均为空 | `pending` | `pending` | `not_executed` |
| N07 `diagnostics-and-native-export` | 显示真实 sendmer 版本诊断；原生目录选择；导出内容与界面一致、SHA-256、无完整 ticket/测试绝对路径 | `pending` | `pending` | `not_executed` |
| N08 `actual-update-check-and-recovery` | 真实生产更新入口；观测本次请求及终态；遇到错误时再次检查并记录按钮恢复 | `pending` | `pending` | `not_executed` |
| N09 `native-graceful-shutdown` | 原生关闭窗口，进程按时正常退出；finally 清理结果也必须合格 | `pending` | `pending` | `not_executed` |
| N10 `target-conflict-and-terminal-edit` | 同名目标旧文件 SHA 不变；唯一新增 target_conflict 失败记录；原生换目录成功；从实际完成态改无效票据；关闭发送端后用有效旧票据发起真实连接并观测 0%，再以新票据完成 | `pending` | `pending` | `not_executed` |
| N11 `new-transfer-reset` | 两个进程通过 New Transfer 清除源、票据、旧结果和旧进度；整个滚动区负断言；空票据与禁用接收动作 | `pending` | `pending` | `not_executed` |
| N12 `unicode-ticket-byte-boundaries` | 含非 BMP 字符的 16,384 / 16,385 UTF-8 字节输入；原生编辑和明确粘贴分别验证；拒绝后完整保留旧值 | `pending` | `pending` | `not_executed` |

macOS 当前只有单独窗口截图脚本，没有上述十二项功能 runner。不得把 macOS 的编译或窗口出现填成十二项通过。

以下断言边界必须跟随报告保留：

- N03 的缺失源错误由核心判为不可重试输入错误。该用例验证“恢复源并重新选择”，真正的 Try again 来自 N05。
- N05 是同一接收进程内重试。最终文件正确不单独证明缓存被复用，也不证明接收进程退出后的恢复。
- N02 的配置文件正确不证明共享上传限速、接收方上限、会话寿命和 TTL 的实际运行效果。
- N08 必须分别记录 `up_to_date`、`available` 或 `error`。请求失败后控件恢复可以证明错误处理路径，但不能称为成功联网检查。`checking_disabled_observed=false` 必须原样保留。
- Linux 锁定的 [AccessKit AT-SPI 0.19.1](https://github.com/AccessKit/accesskit/blob/accesskit_atspi_common-v0.19.1/platforms/atspi-common/src/node.rs) 会给部分已禁用按钮保留 `Enabled` 位。验收报告同时保留 `raw_enabled`、真实 `action_count` 和可操作性判定，不宣称 OS 状态位已修复。N08 的前后状态都要求真实 Action 可用；若观测到稳定的 Checking，则检查当时按钮不可操作，并保留 Action 数量。没有采样到瞬态时记录 `not_observed`。当前正式依赖约束没有包含修复的兼容补丁版本，本轮不替换依赖来源或跨级迁移渲染器。
- fixture 的 expected inventory 在传输前冻结。验收比较完整输出与该清单，并核对源未变化、没有源/目标别名。实际 SHA 结果需要随报告保留，不能只写“文件相同”。
- N10～N12 在 N05 后、N06 前执行，具体顺序以 runner 的 `planned_cases` 为准。
- Linux 当前锁定依赖没有给输入框提供 AT-SPI TextRun。非空内容通过真实聚焦、全选、复制读取，并恢复原剪贴板。空输入不能由剪贴板未变化推定。Linux 的 N11/N12 使用独立的可逆键盘探针：先检查旧状态确已清除，再在末尾粘贴唯一标记、复制并确认应用取得剪贴板所有权、推导原始内容、Undo 并恢复剪贴板。该探针会触发真实编辑事件，报告必须注明；不能把它当作只读接口或输入法验收。Windows 通过 UI Automation ValuePattern/TextPattern 只读检查空值。该检查不执行编辑、Undo 或剪贴板复制恢复。对应字段为 `null`，未执行操作列入 `not_exercised`。
- 只有十二项完整执行、没有 `blocked/failed`、无异常中断、进程退出与清理合格，runner 总体才可为 `passed`。该结果仍不覆盖第 4 节明确列出的未执行项。

## 4. 现有桌面功能覆盖矩阵

“可用入口”说明证据应从哪里取得，不表示已经执行。原生功能与视觉状态按平台分别回填；只完成较低层测试时，不能把整行改成 `passed`。

| 功能 / 场景 | 当前可用入口 | 本候选状态与仍需记录的边界 |
| --- | --- | --- |
| 启动、三页面导航、两种必需窗口尺寸 | U01、U09、N01、V01～V04 | `pending`；实际客户区与可见控件分别检查 |
| 文件、文件夹、保存目录系统选择器 | N03、N04、N07 | Windows/Linux `pending`；macOS `not_executed`；对话框取消路径另行记录 |
| 文件和文件夹真实拖放 | 宿主已有 drop 入口；当前 runner 未触发 OS 拖放 | `not_executed`；包括传输中拖放被拒绝 |
| 票据键入、复制、粘贴、保存与导入 | U02、U04、N03、N04、V01 | `pending`；正常导入不自动接收；导入期间新编辑/新会话优先的原生交错场景 `not_executed` |
| 16,384 / 16,385 UTF-8 字节边界 | U04、V01 的 ASCII 原生边界、N12 | `pending`；N12 含非 BMP 字符，并分别验证原生编辑和明确粘贴动作 |
| auto-copy 开关、默认不覆盖剪贴板、显式保存 | U05、N02、N03、N04 | `pending`；真实系统剪贴板与重启值分别留证 |
| 单文件真实发送/接收及 Unicode 文件名 | U07、N03 | `pending`；需要完整大小和 SHA-256 |
| TM1 目录、嵌套文件、空文件/空子目录与时间戳 | U07、N04 | `pending`；N04 的非空根目录不能代表“根目录完全为空” |
| legacy Collection V0 目录及完全空的源目录 | 当前十二项没有独立原生场景 | `not_executed`；分别记录核心支持结果和 UI 错误/完成语义 |
| 活动角色、文件计数、进度上限与完成摘要 | U01、U03、U06、N03～N05 | `pending`；文件计数有宿主投影测试，原生计数正确性需单独核对 |
| 迟到 Started/Progress/Completed 不回退终态 | U03 | 单测执行 `pending`；确定性队列测试不等同于所有真实调度路径 |
| 接收完成/失败后改票据或保存路径；新尝试进度归零 | U03、U04、N10 | `pending`；N10 必须在真实新连接活动卡上观测 0%，不能由 Failed/Idle 不渲染卡片推定 |
| 同名目标冲突与原文件保护 | N10 | `pending`；冻结原文件 SHA，检查唯一新增 target_conflict 失败记录，再通过原生选择器换目录并验证成功输出 |
| 接收非零进度停止、清理与 Try again | U03、U07、N05 | `pending`；预取消 adapter 测试不能代替中途取消 |
| 发送 Sharing 阶段停止；忙碌动作不可启动新任务 | U01、U03、N03～N05 | `pending`；准备阶段停止/关闭窗口、清理期间重复启动的原生路径 `not_executed` |
| New transfer 清除输入/结果并开始下一项 | U02、N04、N05、N11 | `pending`；N11 对两个真实进程检查输入、源、结果和进度清除；Linux 空输入检查机制和短期观测边界随报告保留 |
| 持久接收缓存：取消后退出，重启同 profile 并复用 | U05/U07 仅覆盖路径与选项映射；N05 不重启接收进程 | `not_executed`；需核心公开证据证明复用和成功导出后的条目清理，不能修改私有缓存 schema 制造状态 |
| cache 开关、TTL、prune 空缓存/在途禁用及统计语义 | U03、U05、U07；N02 配置落盘 | 配置层 `pending`；原生 prune 与 expired/active/unknown/retained 的实际行为 `not_executed` |
| relay、重试、分块、上传限速、接收方上限、会话寿命 | U05、U07、N02 | 输入与映射 `pending`；真实限额/过期/共享速率效果及 relay fallback `not_executed` |
| 历史结果、UTC 日期、详情、重启、确认清理与隐私 | U06、N06 | `pending`；详情选择和不同结果状态色需原生截图复核 |
| 诊断显示、导出、不覆盖已有文件与权限错误 | U06、N07 | 正常原生导出 `pending`；IO 错误有单测入口，真实拒绝权限/重名导出 `not_executed` |
| 打开共享目录、打开接收目录、赞助链接 | 已有宿主动作；runner 未验证外部目标 | `not_executed`；记录 OS 文件管理器/浏览器实际打开的路径或 URL |
| 深色/浅色及重启恢复 | U05、N02、V04 | `pending`；不得由主题参数存在推断像素正确 |
| System 随真实 OS 明暗变化；顶栏快捷切换 | 当前 runner 未切换系统外观 | `not_executed`；OS 切换与应用切换分别留证 |
| 21 locale、搜索浮层、长译文、RTL 与重启 | U09；N02 只操作英语/法语；V01/V04 捕获指定语言 | 低层和已设场景 `pending`；全部语言的原生选择/搜索/长译文与 RTL `not_executed` |
| Tab/Shift+Tab、焦点、键盘选择与编辑 | V01；U02 仅覆盖草稿和输入事件 | Windows 指定路径 `pending`；Linux/macOS 完整键盘路径 `not_executed` |
| IME 组合、候选窗、组合中快照回写、非 BMP 编辑 | U04 仅覆盖字符串范围；当前 runner 不操作 IME | `not_executed`；记录输入法、组合开始/提交/取消和光标位置 |
| 高 DPI、系统字体缩放、多屏迁移、连续缩放 | 当前主要截图为固定倍率；U09 是近似布局 | `not_executed`；窗口逻辑尺寸、客户区像素、倍率和屏幕切换分别记录 |
| 更新检查、异常 manifest、超时与可重试状态 | U08、N08 | `pending`；loopback 测试与真实生产检查分别填写结论 |
| 篡改包/签名不安装且原程序不变 | U08 测试专用 key、payload 与临时 sentinel | 低层执行 `pending`；已安装应用的真实失败不替换路径 `not_executed` |
| 合法签名包下载、安装、重启、版本与数据保留 | 当前 runner 不安装更新 | `not_executed`；合法 payload 验签成功不等于安装成功 |
| 安装、首次启动、升级、卸载及各发布架构 | [release.yml](../.github/workflows/release.yml)、打包脚本仅提供构建入口 | `not_executed`；NSIS/ZIP、AppImage/DEB、macOS DMG/App 与签名、Gatekeeper/公证结果分开记录 |
| 跨机器、NAT/relay、断网、延迟、抖动、丢包与恢复 | [弱网验收说明](weak-network-acceptance.md) | `not_executed`；同机 relay-disabled 流程不覆盖此项；旧 sendmer 0.11 报告不转移到本候选 |
| 退出、进程清理、临时文件与剪贴板恢复 | U03、N09、所有 runner 的清理报告 | 空闲退出 `pending`；Preparing/接收在途退出和异常 OS 终止场景 `not_executed` |

未执行项是验收边界，不自动等于已发现的产品缺陷。发现确定缺陷时，在第 8 节记录具体路径、影响与复现证据。

## 5. 三平台 CI 与原始证据

流程定义：[ci.yml](../.github/workflows/ci.yml)。当前矩阵为 `windows-latest`、`ubuntu-24.04`、`macos-26`。实际 runner 架构必须从日志填写，不能把一个 runner 的通过扩展到该 OS 的所有发布架构。

| 平台 | Source size / fmt / check / strict Clippy / all-features tests / build | 基础原生窗口 | 十二项原生功能 | 原型页面捕获 | run / attempt / job / 证据 |
| --- | --- | --- | --- | --- | --- |
| Windows | `pending`，逐 gate 回填 | V01 `pending` | N01～N12 `pending` | V04 `pending` | `pending`；artifact `native-ui-Windows` |
| Linux | `pending`，逐 gate 回填 | V02 `pending` | N01～N12 `pending` | V04 `pending` | `pending`；artifact `native-ui-Linux` |
| macOS | `pending`，逐 gate 回填 | V03 `pending` | `not_executed` | `not_executed` | `pending`；artifact `native-ui-macOS` |

每次重跑保留原失败链接，并写明修复提交。只重跑一个 job 时，该 job 的结论必须绑定其实际 source SHA；其他平台的旧结论不能自动升级到新 SHA。上游 steps 失败导致未执行的 build/capture 应写 `blocked`，不能写通过。

### 已执行轮次（保留失败证据）

| 候选 / CI run | 已核对的结果 | 尚未通过的具体检查 |
| --- | --- | --- |
| `1e3697586c6bba2af21ed99f1f270eace0ad0465` / [46982154421](https://github.com/bruceblink/alter-sendmer/actions/runs/46982154421) | 三平台 size、fmt、check 和 strict Clippy 通过 | 760 px 长译文导航越界；Windows 更新签名测试的 HTTP fixture 提前断连。后续原生步骤因测试失败未执行 |
| `11aebd9dbf5bd0889dcd6559fe7a5510410a50fa` / [46984351355](https://github.com/bruceblink/alter-sendmer/actions/runs/46984351355) | 三平台 size、fmt、check、strict Clippy、102 项测试和真实程序 build 均通过；Windows/Linux 基础原生截图通过 | Linux 设置状态及主题选项读取失败，诊断内容断言失败，完整流程被阻塞，18 页对照捕获未完成；Windows 完整流程与对照捕获在实际屏幕范围检查处失败；macOS 截图 helper 编译失败 |
| `ce1ffd15fb0a3b2415fd073561f121cc2610e85a` / [46990023104](https://github.com/bruceblink/alter-sendmer/actions/runs/46990023104) | 格式检查定位到圆形状态指示器的一行排版 | fmt 失败；后续检查未执行。`9339ee2` 只修正该 rustfmt 排版 |
| `9339ee2c3dd9025f8ef97b454d87abb0ba27833a` / [46990482557](https://github.com/bruceblink/alter-sendmer/actions/runs/46990482557) | 三平台 size、fmt、check、strict Clippy、102 项测试和 build 通过；Windows/Linux 各生成 18 张真实页面图；Linux 完成同平台 18 对无缩放比较 | 两平台 N02 在不可见 Français 选项处失败，依赖用例 blocked；N07 原生选择器识别失败；Linux N08 的 AT-SPI Enabled 位断言失败；Windows N09 关闭超时。Windows 基准原文 hash 因 CRLF 检出失败；macOS helper 首次 inspect 返回 SIGTRAP，未生成截图 |
| `021e28462c2cc371bad5c93aa9f5bdb56bfd5ba7` / [46993671378](https://github.com/bruceblink/alter-sendmer/actions/runs/46993671378) | fmt 定位到新增组件测试辅助函数 `find_id` 的方法链排版 | 格式门禁失败；原生交互、字体元数据和修正后截图未执行，不能沿用上一轮结论 |
| `d1eb9f172209de473b7e793ce14a147ed9c34376` / [46994416197](https://github.com/bruceblink/alter-sendmer/actions/runs/46994416197) | 三平台 103 项测试和代码质量门禁通过；Windows 完成基础窗口、18 页客户区截图及同平台原型比较；Linux 基础两尺寸客户区截图通过；macOS 两种窗口均取得稳定截图并正常退出 | Windows N02 的缓存保留下拉框贴近视口底部，目标选项不可见；N07 未识别主窗口下的原生目录对话框；依赖用例 blocked。Linux 首次可访问性查询阻塞，功能步骤达到既定 840 秒上限，18 页步骤也达到其 5 分钟上限；未形成用例结果或完整页面索引。macOS 尚无客户区像素验证或完整功能结果 |

第二轮 CI 实际 checkout 为 PR merge commit `0b9c1b580b96ae26d780ceb34a2a5291f82b5bf9`。
GitHub Git 数据确认该提交与候选 `11aebd9` 的 tree 均为
`74fccd76e7fa3d7d2f09c01c520e17c5923289e4`。原始报告保留 merge commit，不改写为候选 SHA。
Linux 实际二进制 SHA-256 为 `669de8f4bfe83f1600ac830c3c21be74d0e36f7d125849771e124f2b41fbd35e`。
该轮 Linux N01、N08、N09 通过；N08 结果为 `up_to_date`，但
`checking_disabled_observed=false`。其他原生用例不能由此推定通过。

`9339ee2` 一轮实际 checkout 为 `eb3439e1c8b38effcd8f2674b0bee77d075ac83b`。
GitHub Git 数据确认其 tree 与候选同为 `0f3953e8f826e2eea7c39016c9aa020eb118c793`。
Linux 功能与 18 页截图使用同一个已剥离调试段的二进制，SHA-256 为
`ce57204f47d78c50caf5ac0c85d57275a393f26b2b25a2f32a8b63e159683386`；Windows 对应 SHA-256 为
`89ee0ad560419aebab4af589e3f26989a5280972f6bf5993bdabd87937b9ebfd`。
Linux N01/N09、Windows N01/N08 通过，其余状态按该轮原始报告保留。
macOS 的旧 helper 未保留失败 stderr，所以“进程尚未完成应用注册”只是有代码依据的候选原因。
后续修改允许在 30 秒启动等待内观测未注册状态，并保留 helper 错误详情；尚需新一轮原生执行证明。

`d1eb9f1` 一轮实际 checkout 为 `459c9b0d6d47ce781a31a8ccb33a97d54886fa32`。
GitHub Git 数据确认其 tree 与候选同为 `94680d87923bbe1cb213a904410446b948a1d3df`。
Windows 实际二进制 SHA-256 为 `92448e69d3567082ca678affd24bb25a4cd7028aeebdc96fed39c43fe2602525`；
macOS 对应 SHA-256 为 `1bbcdce46f09f9da90ebe0cf833b4ac6f634cb8ba599bca23dd65414fa8f3ca3`。
Linux 两尺寸基础截图记录的二进制 SHA-256 为 `e313c8826d1abc9497e5a16c043a27e004447873aeef4e52c49f23a547aa97e9`。
Linux 功能目录只留下发送进程日志，接收进程尚未启动；没有完整的逐进程退出证据。
因此这轮既不能判定真实传输失败，也不能记为功能或清理通过。后续报告增加原子落盘的
用例开始/错误/中断状态和不含输入内容的原生请求日志，保留原有总时限。
全桌面 `Cache.NONE` 与递归清缓存是有代码依据的候选原因，旧包没有 C 栈，不能确定
具体死等函数。后续修正保留桌面注册缓存，仅在应用内部保留 `PARENT|CHILDREN` 结构缓存；
名称、角色、状态和接口仍从真实节点读取。候选控件先按身份筛选，再读取实时状态与 Action。
每个原生请求另有 20 秒 Python 栈记录和 25 秒调度截止；若 C 调用不返回，Python 信号
不能硬中断它，因此外层总时限仍保留。
Windows N01/N08/N09 通过。macOS 实际记录 `AXIsProcessTrusted=true` 与屏幕捕获能力可用。
两张窗口图分别为 1024×674 和 760×593，包含原生窗框，不能把它们当作请求的
1024×720 与 760×560 客户区图。新增 AX/显示模式探针用于采集真实控件和几何信息，
不修改显示模式、不推定标题栏高度，其 `collected` 也不等于功能或视觉通过。

自动审查指出普通输入不能在回读超时后返回成功。Windows/Linux 的 `set_text` 现要求
真实焦点、完整原生值回读一致以及剪贴板恢复。仅 N12 的预期拒绝与清空步骤使用
`attempt_text`；该操作返回 `accepted=null`，由后续的新错误、保留值或真实空值断言判定。
两次超限拒绝之前都先检查不存在旧错误。新的驱动行为仍须通过后续原生执行复验。

这些已完成轮次不替代最终候选表。后续产品或验收脚本修改需要各自的复验记录。

| 证据编号 | 文件与范围 | 不能据此认定的事项 |
| --- | --- | --- |
| V01 | Windows `capture-report.json`、`environment.json`、`native-exit.json`、`nsh-*.png`、stdout/stderr 和 step 日志；两尺寸页面、语言浮层、焦点、剪贴板、ASCII 字节边界 | 该 `capture-report.json` 没有通用 `status` 字段，须同时核对脚本退出、observations 与清理。不能推定真实传输/IME/高 DPI 通过 |
| V02 | Linux `capture-report.json`、`capture-launch.log`、`vulkan-summary.log` 和两尺寸窗口 PNG | 非空白稳定帧只证明窗口渲染；不证明输入或传输 |
| V03 | macOS `capture-report.json`、helper 编译日志、窗口 PNG；记录 CGWindow 与实际图片像素、AX 能力、正常退出 | 含原生窗框，`client_geometry_verified=false`；不能作为等尺寸客户区对比，也不证明选择器、设置或传输 |
| V04 | `capture-native-pages.py` 的 `native-index.json`、页面 PNG、进程日志；三页面×深浅色×1024×720/760×560/1440×1024 | 捕获成功不自动等于视觉通过；空闲真实 profile 不含原型的演示任务。当前 Windows/Linux 入口不代替 macOS |
| V05 | 原型 `reference-index.json`；逐对 `comparison.json`、`side-by-side.png`、`overlay.png`、`difference-x4.png`；人工审阅记录见 design-qa | 像素相似度不自动判通过；必须同尺寸，不缩放、不遮盖差异，并注明真实/演示内容差异 |
| N-REPORT | `native-functional-report.json`、case evidence、screenshots、失败栈、可访问性树、进程日志、cleanup 和 artifact_cleanup；Linux 另有 `acceptance-exit.txt` | 不能省略 failed/blocked case；不能把清理后的 fixture 文件缺失当传输失败，也不能在未保存 SHA 结果时只依赖截图 |

CI 上传的 evidence 目录会排除 fixture、received、cache、downloads 和票据文件。归档应保留报告中的冻结清单、实际 SHA、运行环境和错误摘要。不得为了补证把完整 bearer ticket、文件内容或无关用户路径写进公开报告。

## 6. 视觉与平台固有限制

最终截图按 [design-qa.md](../design-qa.md) 逐对复核。每个页面、尺寸、locale、theme 的结果单独填写。字体、布局、颜色、阴影和交互分别判断，不能以静态代码尺寸值代替原生像素。

NSH 0.7.2 的 GPUI 后端明确不绘制普通 `filter: blur()`、`backdropFilter` 和 `mixBlendMode`。因此顶栏 `.backdrop_blur(...)` 的 API 调用不是背景模糊已实现的证据。此项应保留为与浏览器原型的已知平台差异，不能在验收报告中省略。[官方 GPUI 边界](https://github.com/longbridge/nsh/blob/v0.7.2/docs/dev/gpui.md#not-implemented-or-different)

同一字体 stack 不保证各 OS 安装相同字体。GPUI 对可变字体字重也有已知限制。记录实际字体、系统字体倍率与像素倍率；标题的测量代码或近似文字引擎测试不能代替原生字形与折行检查。

## 7. 可重复执行命令与报告字段

以下命令从仓库根目录执行。每个输出目录必须是新的绝对路径。脚本本身不会使未执行项变成通过。

### 编译和测试

```sh
python3 scripts/check-rust-size.py
cargo fmt --all -- --check
cargo check --workspace --all-targets --locked
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --all-features --locked
cargo build --locked --bin alter-sendmer
```

### Windows 真实桌面

需要交互式桌面和可用的 Python。基础输入脚本使用 Windows PowerShell 的 STA 进程。以下路径仅为每次运行更换的示例：

```powershell
powershell -NoLogo -NoProfile -Sta -File scripts/test-windows-native-ui.ps1 -OutputDirectory C:\Temp\alter-sendmer-native-RUN_ID
python scripts/test-desktop-native.py C:\Temp\alter-sendmer-functional-RUN_ID --binary target/debug/alter-sendmer.exe
python scripts/capture-native-pages.py C:\Temp\alter-sendmer-pages-RUN_ID --binary target/debug/alter-sendmer.exe --locale zh-CN
```

### Linux 真实桌面

依赖见 CI 的 Linux 安装步骤：Xvfb/X11、D-Bus、AT-SPI Python bindings、GTK portal、窗口管理器、xclip、ImageMagick、Mesa Vulkan 等。包装器使用私有显示与桌面配置，不对用户现有桌面注入测试状态。

```sh
bash scripts/capture-ui-acceptance-linux.sh /tmp/alter-sendmer-native-RUN_ID target/debug/alter-sendmer zh-CN dark
bash scripts/test-desktop-native-linux.sh /tmp/alter-sendmer-functional-RUN_ID target/debug/alter-sendmer
bash scripts/test-desktop-native-linux.sh /tmp/alter-sendmer-pages-RUN_ID target/debug/alter-sendmer --capture-pages
```

### macOS 窗口及原型对比

macOS 需要实际桌面会话、Swift 编译器和系统允许的窗口捕获权限。权限阻止捕获时记录 `blocked` 及具体错误，不用其他平台截图替代。

```sh
python3 scripts/capture-ui-acceptance-macos.py /tmp/alter-sendmer-macos-RUN_ID --binary target/debug/alter-sendmer --locale en --theme dark
python3 scripts/native_ui_macos.py /tmp/alter-sendmer-macos-probe-RUN_ID --binary target/debug/alter-sendmer
python3 scripts/capture-prototype-reference.py /tmp/alter-sendmer-reference-RUN_ID
python3 scripts/compare-ui-screenshots.py <reference.png> <native.png> \
  --output /tmp/alter-sendmer-comparison-RUN_ID \
  --state-note '<平台、页面、locale、theme、尺寸、真实内容与演示内容差异>'
```

原型捕获需要 Playwright/Chromium；图片比较需要 Pillow。macOS 当前窗框截图不能直接传入客户区等尺寸对比并宣称通过。
AX 探针保留实际控件树、可执行 Action、可写 Value、窗口边界及显示模式清单。
没有唯一可验证客户区时记录 `unavailable`，不使用固定窗框补偿。其正常退出只证明采集完成。

### 回填所需字段

| 分组 | 必填信息 |
| --- | --- |
| 候选 | 完整 commit/tree SHA、dirty 列表/补丁摘要、二进制 SHA-256、Cargo.lock SHA-256、编译选项 |
| 执行 | 命令、UTC 开始/结束时间、退出码、runner/OS/架构、run/job/attempt 链接 |
| 显示 | 窗口系统、GPU、逻辑尺寸、实测客户区像素、DPI/字体倍率、locale、theme、实际字体 |
| 功能 | 原始 case 名称、status、前置依赖、真实操作、断言与观察值、错误和失败截图 |
| 数据 | 冻结 expected inventory、实际输出 inventory、每文件 SHA-256/大小、空目录、时间戳容差、源未变/非别名验证 |
| 生命周期 | 开始/停止/终态、非零进度证据、重试是否同进程、清理完成、PID、正常/强制退出和残留 |
| 更新 | 检查实际 outcome、是否观测 checking disabled、HTTP/manifest/timeout/验签错误类别、安装前后版本与原程序摘要 |
| 证据 | artifact 链接、报告路径、图片 SHA-256、逐图复核结论、原始失败与重跑关系、明确 exclusions |

现有 runner 不能输出的字段由人工附录补充，并注明采集方式。不得把建议字段写成已经由脚本断言的事实。

## 8. 最终结论与缺陷回填区

| 项目 | 当前记录 |
| --- | --- |
| 最终候选及证据一致性 | `pending` |
| 三平台构建/测试门禁 | `pending` |
| Windows 原生功能 | `pending` |
| Linux 原生功能 | `pending` |
| macOS 原生完整功能 | `not_executed` |
| 原型视觉验收 | `pending`，详见 design-qa |
| 安装与真实签名更新闭环 | `not_executed` |
| 弱网、IME、真实拖放、多屏高 DPI | `not_executed` |
| 未解决 P0/P1/P2 | `pending`：填写具体缺陷链接与复现证据，空白不表示零缺陷 |
| 可声明完成的范围 | `pending`：按已执行的平台与场景填写，不能只写“桌面全部通过” |

缺陷记录使用以下字段：`编号 / 严重程度 / 候选 SHA / 平台 / 前置状态 / 实际操作 / 预期与实际 / 原始证据 / 修复 SHA / 复验结果`。失败用例、明确平台差异和未执行场景分别记录，不互相抵消。
