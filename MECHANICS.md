# OpenLab 复刻数值与规则记录

本文件记录从原程序 `ClawsGO.exe`（版本 1.1.5，Electron 壳 + `resources/app.asar`）静态提取的界面常量、行为规则，以及开源复刻版自己的实现参数。原程序没有运行；证据来自解包后的 `app.asar` 产物（证据 `ev_5c2a1445ee6d4d1462a38a0c57ee35dec8bf13289fa6833c7569f24293a39c16`，JS 应用图 `ev_285946fbf43e05c9ff17c929a5a9e0173bb9de0e3cc01a435293bbbbc8d50b4e`，PE 概览 `ev_fc7635dd162ec0a8f3dbc9a58f7e7475797feda31e12e52d9da09a43b17dfe40`）。

原程序是 Electron 应用，主要逻辑在 JavaScript 中而非 `ClawsGO.exe` 本机代码里；因此下面用“`app.asar!/路径::函数/变量` + 行号（美化后的可读产物）”作为函数地址的等价定位。原生 PE 入口点仅为 `0x1421e8740`，启动后加载 Electron 与 asar。

## 1. 原应用结构、登录与网络规则

| 规则 | 值 | 来源 |
| --- | --- | --- |
| 窗口尺寸 | 1280 × 800 逻辑像素 | `app.asar!/dist/window.js::createWindow` 第 64–65 行 `width: 1280, height: 800` |
| 窗口初始位置恢复 | 保存的 bounds 只有与当前显示器工作区相交才恢复 | `dist/window.js::restoredBounds` 第 54–60 行 |
| 关闭窗口 | 关闭即隐藏（macOS 与 Windows 同律），真正退出走 `quitting` 旗 | `dist/window.js` 第 87–103 行 |
| 主进程区域 | `region: "cn"`，站点 `clawsgo.cn`；国际版 `clawsgo.ai` | `package.json`、`dist/region.js` 第 4–8 行 |
| 登录墙 | 手机号登录（验证码 / 密码）或浏览器登录接力 `clawsgo://auth?code=...` | `dist-app/assets/login-DOgrHLtw.js` 第 1939–2139 行；`dist/main.js` 第 49–77 行 |
| 本地任务前提 | 必须存在 `device.<region>.json`（apiUrl、deviceId、deviceToken、workspaceRoot）才会启动 daemon；未注册时只是“纯壳” | `dist/device.js::readConfig` 第 24–55 行、`dist/daemon.js::startDaemon` 第 93–106 行 |
| 原应用任务执行 | 云端主机（Ubuntu 24.04 LTS + macOS 图形界面）或本地 daemon（node-pty、Git Bash） | `dist-app/assets/chat-CKT6hMyg.js` 文案与 `dist/daemon.js` 第 8–21、109–124 行 |
| 应用自动更新 | 使用 electron-updater | `package.json` 依赖、`dist/update.js` |

**开源复刻版对应实现：** 去掉登录墙、设备注册、云端主机和 daemon。用户直接填写 OpenAI 兼容的 `Base URL`、`API Key` 和模型列表，从本机访问。没有任何账号字段或设备令牌。

## 2. 原应用界面数值

| 数值 / 规则 | 原应用值 | 来源（可读产物行号） |
| --- | --- | --- |
| 侧栏默认宽度 | 240 px | `dist-app/assets/sidebar-dwq0w3K0.js` 第 154–158 行 `clawsgo_sidebar_width` |
| 侧栏最小 / 最大宽度 | 200 / 400 px | 同上 |
| 主内容列最大宽度 | 672 px（Tailwind `max-w-2xl` = 42rem） | `dist-app/assets/chat-CKT6hMyg.js` 第 3569 行；`ChatMessages-CS59uNKM.js` 第 1030–1032 行 |
| 对话消息列最大宽度 | 672 px，内边距 16 px，消息间距 24 px（`gap-6`） | `ChatMessages-CS59uNKM.js` 第 1030–1032 行 |
| 主页顶部留白 | 11svh | `chat-CKT6hMyg.js` 第 3569 行 `pt-[11svh]` |
| 主页卡片列 | 1.25fr : 1fr，间距 10 px（`gap-2.5`） | `chat-CKT6hMyg.js` 第 2951–2954 行 |
| 主页卡片圆角 | 24 px（`rounded-3xl`） | `chat-CKT6hMyg.js` 第 2932、2958 行 |
| 研究卡片最小高度 | 336 px（`min-h-84` = 21rem） | `chat-CKT6hMyg.js` 第 2958 行 |
| 指南 / 接力卡片最小高度 | 160 px（`min-h-40` = 10rem） | `chat-CKT6hMyg.js` 第 2966 行 |
| 主页标题字号 | 30 px（`text-3xl`），副标题 15 px | `chat-CKT6hMyg.js` 第 3426、3586 行 |
| 问候语时间分段 | 小时 < 6 晚上好；< 12 早上好；< 18 下午好；其余 晚上好 | `chat-CKT6hMyg.js::Py`（美化产物第 3358–3361 行） |
| 主页问候示例 | `早上好/下午好/晚上好`，有用户名时追加 `, 用户名` | `chat-CKT6hMyg.js` 第 83–91、3425–3428 行 |
| 任务筛选 | 全部 / 我的 / 待处理（`all` / `mine` / `attention`） | `chat-CKT6hMyg.js` 第 326–338 行 |
| 发送快捷键 | Enter 提交；Shift+Enter 换行（ProseMirror `splitBlock`） | `ChatInput-nk-r-61G.js` 第 14195 行 `handleKeyDown` |
| 输入框圆角 | 24 px（`rounded-3xl`） | `ChatInput` 容器样式（`rounded-t-3xl` 等） |
| 输入框工具行 | 文件夹、添加文件、模型/模式/推理/上下文档位、发送/停止 | `ChatInput-nk-r-61G.js` 第 15267–15669 行 |
| 主面板边距 | 上下 8 px（`md:my-2`），圆角 24 px，1 px 边框 + 轻阴影 | `_shell-Nyl8lgju.js` 第 7168–7174 行 |

### 2.1 颜色令牌（Tailwind CSS v4 `:root`）

来源：`app.asar!/dist-app/assets/index-BX0A8zDO.css` 的 `:root` 自定义属性（OKLCH），由脚本按 OKLab→sRGB 公式换算：

| 令牌 | 浅色 | 深色 |
| --- | --- | --- |
| background | `#FFFFFF` | `#171717` |
| foreground | `#0A0A0A` | `#FAFAFA` |
| popover / card | `#FFFFFF` | `#262626` |
| primary | `#171717` | `#E5E5E5` |
| primary-foreground | `#FAFAFA` | `#171717` |
| muted / surface | `#F5F5F5` | `#404040` |
| muted-foreground | `#737373` | `#A1A1A1` |
| border | `#E5E5E5` | 约 `#303030`（白色 10% 叠层） |
| sidebar | `#FAFAFA` | `#222222` |
| sidebar-foreground | `#404040` | `#FAFAFA` |
| ring | `#A1A1A1` | 约 `#737373` |
| destructive | `#E7000B` | 约 `#FF6467`（我们选用的可读替代） |
| link | `#155DFC` | 约 `#60A5FA`（可读替代） |
| 圆角基准 `--radius` | 0.625rem = 10 px | 同左 |

登录页左侧网格渐变三色：`#FF9FFC`、`#5227FF`、`#B497CF`，来源 `dist-app/assets/login-DOgrHLtw.js` 第 2003–2005 行。开源复刻版没有登录页，因此这三色只作为设计参考保留，不进入 `mechanics.json` 的实际行为值。

### 2.2 模型档位选项（原应用 UI 存在，开源版保留为可调项）

| 选项组 | 原应用可选值 | 来源 |
| --- | --- | --- |
| 模式 Mode | `quick` 快速、`solo` 单体、`delegate` 主从、`cluster` 集群 | `ChatInput-nk-r-61G.js` 数组 `GI` 第 14841–14865 行 |
| 推理强度 Effort | `low` 低、`medium` 中、`high` 高、`xhigh` 极高、`max` 极限 | `ChatInput-nk-r-61G.js` 数组 `KI` 第 14866–14886 行 |
| 上下文档位 Context | `256k`、`512k`、`1m`（文案分别说明 256K/512K/1M token，接近上限自动压缩） | `ChatInput-nk-r-61G.js` 数组 `qI` 第 14887–14900 行、第 356–364 行 |
| 默认档位 | 单体 / 中 / 256K（根据界面默认显示与 `Te !== "256k"` 判断，精确默认值未在静态产物中直接确认，标为估算） | `ChatInput` 第 15382 行等；`estimated: true` |

**开源版实现：** 保留上述选择器与中文标签；`quick` 会在系统提示词里说明“不调用工具直接回答”；其余模式当前只写入模式说明，不会真的启动子智能体（见第 4 节限制）。上下文档位只用于请求历史的粗略预算裁剪与用量环估算（按 1 token ≈ 3 字节保守估算），不改变模型服务端的实际上下文窗口。

### 2.3 原应用回放参数（观察记录，不在首版实现范围）

`dist-app/assets/_conversationId-B4kSP3iE.js` 第 702–708 行 `$l`：`typingMsPerChar: 45`、`textCps: 60`、`gapMaxMs: 3000`、`partGapMs: 300`、`runLogGainMs: 2000`；另有重放调参上下限（第 1150–1215 行）和播放倍率 `0.25…4`（第 1030–1044 行）。首版开源复刻未实现对话回放，因此这些值不写入 `mechanics.json`。

## 3. 开源复刻版自己的实现参数

以下参数来自本仓库 `app/src/`，原应用没有对应实现或数值，属于开源版设计决定；`mechanics.json` 中 `source` 指向 `app/src/...`。

| 参数 | 值 | 来源 |
| --- | --- | --- |
| 默认服务预设 | `Ollama 本地`，`http://127.0.0.1:11434/v1`，默认模型 `qwen2.5:7b`，API Key 可空 | `app/src/config.rs::Config::default`、`Preset::Ollama` |
| 服务预设列表 | DeepSeek、OpenAI、OpenRouter、Ollama 本地、LM Studio、vLLM / 内网、自定义 | `app/src/config.rs::Preset::ALL` |
| 环境变量预置 | `OPENLAB_BASE_URL` / `OPENLAB_API_KEY` / `OPENLAB_MODEL`，兼容 `OPENAI_BASE_URL` / `OPENAI_API_KEY` / `OPENAI_MODEL` | `app/src/config.rs::Config::load` |
| 数据目录 | `OPENLAB_DATA_DIR`，否则 `%APPDATA%\OpenLab`（Windows）/ `~/Library/Application Support/OpenLab`（macOS）/ `$XDG_CONFIG_HOME/openlab` 或 `~/.openlab` | `app/src/config.rs::data_dir` |
| 对话接口 | `POST {base_url}/chat/completions`，`stream: true`，解析 `text/event-stream` 的 `data:` 行，兼容 `delta.content`、`delta.reasoning_content` 以及非流式 JSON 回退 | `app/src/llm.rs::run_chat`、`build_payload` |
| 模型列表接口 | `GET {base_url}/models`，读取 `data[].id` | `app/src/llm.rs::fetch_models` |
| 图像接口 | `POST {base_url}/images/generations`，`n=1`、`response_format=b64_json`，支持 `b64_json` 与 `url` 两种返回 | `app/src/llm.rs::generate_image` |
| Base URL 归一化 | 去掉末尾斜杠和误粘贴的 `/chat/completions` 后缀 | `app/src/config.rs::normalize_base_url` |
| HTTP 超时 | 连接 15 s，读 600 s，写 30 s | `app/src/llm.rs::agent` |
| 默认温度 | 0.7（范围 0.0–2.0） | `app/src/config.rs` |
| 附件上限 | 最多 8 个；单个正文 4 MiB、DOCX 32 MiB、正文 XML 16 MiB；超限提示，不截断导入；支持预览编辑并另存新文件 | `app/src/documents.rs` |
| 截图模式 | 逻辑窗口 1280×800；请求第 60 帧截图，至少绘制 120 帧后退出；`with_active(false)`；Windows 使用 `WindowLevel::AlwaysOnBottom`；macOS 使用 `with_activate_ignoring_other_apps(false)` | `app/src/main.rs`、`app/src/app.rs::screenshot_tick` |
| 启动参数 | `--screenshot <file.png>`（也接受 `--screenshot=<file.png>`） | `app/src/main.rs::parse_screenshot_arg` |
| 界面最小窗口 | 960×640 逻辑像素 | `app/src/main.rs` |
| 主面板圆角 / 边距 | 24 px / 8 px | `app/src/app.rs::draw_main` |
| 历史裁剪预算 | `context_tokens × 2` 字节（至少 64 KiB），从最新消息往前保留 | `app/src/llm.rs::build_payload` |

## 4. 复刻范围与已知差异

**已复刻：**
- 免登录桌面工作台：侧栏、任务历史搜索与筛选（全部/我的/待处理）、可折叠/拖宽侧栏、主页问候与三张卡片、底部圆角输入框。
- 外部/内网模型：自定义 Base URL、API Key（可空）、模型列表、预设、模型探测、SSE 流式输出、停止生成、推理强度/模式/上下文档位选择器、温度与系统提示词。
- 本地持久化：会话、消息、附件元数据、生成图片和设置保存在本机 JSON 目录；无遥测、无远程页面。
- 核心任务体验：Markdown 渲染（标题、列表、引用、代码块与复制、粗体/斜体/行内代码/链接）、思考过程折叠、错误提示与重试、任务信息面板、删除任务/清空任务确认。
- 附加页面：图像生成（OpenAI 兼容 `/images/generations`）、主机信息、技能提示词模板、本地团队/昵称、实验室诊断、帮助/关于。
- 文件拖入与文件选择（读取文本内容随消息发送）、工作目录选择（把路径和目录项名称作为上下文提示）。

**未实现（原应用有而开源首版没有）：**
- 云端主机、设备注册、本地 daemon、PTY 终端、SSH 主机、真子智能体/集群调度与工具调用；模式选择器目前只改变系统提示词说明。
- 对话回放与播放速度调节。
- 原应用的内置计费、套餐、邀请码、支持工单、团队多用户协作、管理员后台与自动更新。
- 原应用内置模型（ClawsGO Lithium/Silicon/Titanium 等）的专有路由；用户自备 OpenAI 兼容模型替代。
- 原应用的自动压缩、上下文缓存切换提示、任务标题自动生成等细节行为。

**估算项：**
- 默认模式/推理强度/上下文档位（单体/中/256K）：依据界面默认标记推断，标为 `estimated`。
- 上下文档位对应的精确 token 数（256000/512000/1000000）：原应用文案写 256K/512K/1M，精确实现未在静态产物中出现；开源版用作估算预算，标为 `estimated`。
