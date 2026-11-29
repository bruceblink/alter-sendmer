# NSH 原生传输工作区原型

这个原型对应 A13.1 的第一条可审查切片。它验证桌面和移动宽度下的工作区层级、传输状态和主要交互。

## 交互范围

- 传输工作区、活动记录和传输设置之间的导航。
- 文件选择入口和接收票据的原生表单校验。
- 活动任务的暂停、继续和取消反馈。
- 历史记录详情、清除已完成记录和主题切换。
- 传输设置的保存反馈。
- 主内容使用独立滚动区域，侧边导航和设置入口保持稳定。

## NSH 组件映射

| 原型区域 | NSH vertical slice 组件 | 生产边界 |
| --- | --- | --- |
| 顶部栏与侧栏 | `AppShell`、`WorkspaceNav` | 只持有当前视图和可访问的导航状态 |
| 发送与接收面板 | `TransferComposer` | 调用 AlterSendmer 的 `Transfer Adapter` |
| 活动传输列表 | `TransferCard`、`StatusTimeline` | 只消费 sendmer 事件投影 |
| 活动详情 | `TransferDetail` | 展示安全摘要和可重试状态 |
| 传输设置 | `SettingsPanel` | 映射 `SendOptions`、`ReceiveOptions` 和本地偏好 |

原型中的进度和历史数据是演示数据。NSH vertical slice 接入时保留这些状态边界，替换为真实的
`sendmer 0.13.0` adapter 事件。原型不读取 sendmer 的私有缓存、连接或协议字段。

## 打开方式

在本目录启动静态服务，然后打开 `index.html`。例如：

```sh
python3 -m http.server 4173 --directory prototypes/native-transfer-workspace
```

建议验收窗口使用 1440x1024、1024x720 和 390x844。移动宽度应保持导航、表单、进度和设置控件可操作。
