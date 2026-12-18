# OpenLab

一个开源、本地优先、免登录的桌面科研助手。界面与核心工作流参考 ClawsGO 的桌面工作台重建，但不包含其账号体系、云端主机、设备守护进程或内置计费；模型由使用者自行配置。

使用 **Rust + eframe/egui** 构建，可直接连接外部或内网的 OpenAI 兼容模型服务。

## 功能

- **免登录**：没有账号、手机号、邀请码或设备注册，打开即用。
- **自带模型**：在设置里填写服务地址、API Key（本地模型可留空）和模型列表；内置 DeepSeek、OpenAI、OpenRouter、Ollama 本地、LM Studio、vLLM / 内网等预设。
- **内网可用**：支持 `http://` 内网地址与内网域名；不加载远程页面、不发送遥测；可用环境变量预置部署。
- **流式对话**：OpenAI 兼容 `POST /chat/completions`，SSE 流式输出，支持 `reasoning_content` 思考过程折叠显示。
- **本地工作台**：任务历史（全部/我的/待处理、搜索、删除）、主页问候与三张引导卡片、模型/模式/推理强度/上下文档位选择器、深色与浅色主题。
- **Markdown 显示**：标题、列表、引用、代码块与复制、粗体/斜体/行内代码/链接。
- **文档读写**：选择或拖入 DOCX、UTF-8 文本或 Markdown，点击附件可预览。点击回复下的“编辑并另存为”可修改并保存新文件，不覆盖原件。Word 仅提取正文和表格文字，导出不保留原排版或图片。修改稿需重新添加才能发送。
- **数据范围**：发送消息时附件正文会交给所选模型并存入本地历史；选定工作目录后，路径和部分条目名称也会发给模型。处理内网资料前请核对服务地址。
- **图像生成**：在「图像生成」页调用兼容的 `POST /images/generations`，作品保存在本地。
- **技能与诊断**：内置研究提示词模板、主机信息、连接自检、实验室状态页。
- **截图模式**：`--screenshot <file.png>` 会在后台绘制约 120 帧并保存窗口 PNG 后退出。

## 构建与运行

需要 Rust 工具链（建议 1.81 及以上）。

```bash
cargo build --release
target\release\openlab.exe
```

开发模式：

```bash
cargo build
target\debug\openlab.exe
```

带截图参数运行（会在 120 帧后自动退出）：

```bash
target\debug\openlab.exe --screenshot shots\now.png
```

## 连接模型

设置 → 模型：

- **Ollama 本地**：`http://127.0.0.1:11434/v1`，默认模型 `qwen2.5:7b`，API Key 可留空。
- **LM Studio**：`http://127.0.0.1:1234/v1`。
- **vLLM / 内网**：例如 `http://192.168.1.20:8000/v1`，填写实际部署的模型名称。
- **DeepSeek / OpenAI / OpenRouter**：填入对应 API Key。

Base URL 会自动追加 `/chat/completions`；模型探测会调用 `GET {base_url}/models`。

部署到内网时也可以用环境变量覆盖本地设置：

- `OPENLAB_BASE_URL`（或 `OPENAI_BASE_URL`）
- `OPENLAB_API_KEY`（或 `OPENAI_API_KEY`）
- `OPENLAB_MODEL`（或 `OPENAI_MODEL`）
- `OPENLAB_DATA_DIR`（自定义本地数据目录）

## 数据存储

默认位置：

- Windows：`%APPDATA%\OpenLab\`
- macOS：`~/Library/Application Support/OpenLab/`
- Linux：`$XDG_CONFIG_HOME/openlab/` 或 `~/.openlab/`

包含 `settings.json`、`conversations.json` 和 `images/`。所有记录保存在本机；只有发送消息、测试连接或生成图片时才会访问你配置的模型地址。

## 测试

```bash
cargo test
```

包含 OpenAI 兼容模型列表解析、SSE 流式对话（含推理内容）与 base64 图像生成的本地回环测试，不需要外网。

## 已知限制

- 首版聚焦本地对话工作台，不包含原应用的云端主机、设备守护进程、PTY 终端、SSH 主机、真子智能体/集群调度与工具执行。
- 模式选择器目前只改变系统提示词说明，不会真正并行调度子智能体。
- 上下文档位（256K/512K/1M）仅用于本地请求预算裁剪与用量估算，实际上限由模型服务决定。
- 不包含对话回放、内置计费/套餐/邀请、团队多人协作和自动更新。
- HTTPS 使用系统/内置受信任根证书；自签证书环境建议使用内网 HTTP 或在系统中信任证书。

更详细的原始应用数值、函数定位与差异记录见 [MECHANICS.md](MECHANICS.md)。

## 许可

MIT License，见 [LICENSE](LICENSE)。
