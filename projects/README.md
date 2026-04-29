# projects/

本目录是教程第 15、16 章对应的可编译 Cargo 工作区。

| 子项目        | 章节   | 内容                                             |
| ------------- | ------ | ------------------------------------------------ |
| `mini-top`    | 第 15 章 | 仿 htop 的实时任务管理器                         |
| `claude-tui`  | 第 16 章 | 调用 Anthropic API 的流式 TUI 聊天客户端         |

## 怎么跑

```bash
cd projects

# 任选一个跑：
cargo run -p mini-top
cargo run -p claude-tui

# 一次性编译两个，看是否都通过
cargo build --workspace
```

> `claude-tui` 需要环境变量 `ANTHROPIC_API_KEY=sk-ant-...`，或在
> `~/.config/claude-tui/config.toml` 里写 `api_key = "..."`。

## 目录结构

```text
projects/
├── Cargo.toml         (workspace 根)
├── README.md
├── mini-top/
│   ├── Cargo.toml
│   └── src/
│       ├── main.rs
│       ├── tui.rs
│       ├── app.rs
│       ├── system.rs
│       ├── theme.rs
│       └── widgets/
│           ├── mod.rs
│           ├── header.rs
│           └── proc_table.rs
└── claude-tui/
    ├── Cargo.toml
    └── src/
        ├── main.rs
        ├── tui.rs
        ├── app.rs
        ├── action.rs
        ├── chat.rs
        ├── config.rs
        └── ui/
            ├── mod.rs
            ├── history.rs
            └── input.rs
```

## 与教程章节的关系

代码与第 15、16 章的内容**严格对应**——章节里的代码片段就是从这里抽取出来的。
但为了独立编译、避免依赖循环，少量小细节做了实践上的调整：

- 公共类型加了必要的 `Clone` / `Default` 派生。
- `Anthropic` 客户端用 `async-stream` 直接产出 `Stream<Item = Result<StreamEvent>>`，
  不再依赖额外的 `eventsource-stream` crate。
- 在 `mini-top` 的 `kill_selected` 中默认只打日志（教学示例），
  你可以按章末练习把它改成真正发送信号。

如果你只想读代码，本目录是单一权威来源；
如果你想读叙述加代码，请回到对应章节。
