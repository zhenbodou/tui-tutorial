# 第 10 章 状态管理与应用架构（Elm/MVU 模式）

写到这里，你已经可以做出能运行的 Ratatui 程序。这一章我们退一步谈"**怎么组织代码**"。一个 100 行的 demo 怎么写都没问题，但当你的 App 有 5 个页签、2 个弹窗、1 个后台轮询任务、3 个全局快捷键时，结构就开始重要了。

## 10.1 立即模式 + 状态归你管 = 自然适合 MVU

回顾一下 Ratatui 的渲染模型：

- 每一帧，Ratatui 调用 `app.ui(frame)`，根据 `app` 的当前状态描述这一帧。
- 应用状态由我们持有，Ratatui 不管。

这个模式天然契合**Elm Architecture**（也叫 **MVU**：Model-View-Update）。它把一个应用的运转分成三件事：

```text
       ┌────────────┐
       │   Model    │  应用的全部状态
       └──────┬─────┘
              │
   ┌──────────┴───────────┐
   ▼                      ▼
┌──────┐               ┌──────────┐
│ View │── render ────▶│ Terminal │
└──┬───┘               └──────────┘
   │
   │ events (key, tick, async msg, ...)
   ▼
┌──────────────┐
│   Update     │  纯函数: (Model, Msg) → Model
└──────┬───────┘
       │
       └──── 更新后回到 Model
```

- **Model**：唯一的"应用状态结构体"。
- **View**：纯函数，把 Model 渲染成画面。
- **Update**：纯函数，处理事件 / 消息，**返回新 Model**（或修改现有 Model）。

这是一种已被证明非常适合 TUI 的架构。

## 10.2 一个 MVU 计数器

```rust
// 用消息描述"会发生什么"
enum Msg {
    Increment,
    Decrement,
    Reset,
    Quit,
}

struct Model {
    counter: i32,
    quit:    bool,
}

impl Model {
    fn new() -> Self { Self { counter: 0, quit: false } }
}

fn update(model: &mut Model, msg: Msg) {
    match msg {
        Msg::Increment => model.counter += 1,
        Msg::Decrement => model.counter -= 1,
        Msg::Reset     => model.counter = 0,
        Msg::Quit      => model.quit = true,
    }
}

fn view(model: &Model, frame: &mut Frame) {
    let para = Paragraph::new(format!("Counter = {}", model.counter))
        .block(Block::bordered().title(" Counter "));
    frame.render_widget(para, frame.area());
}

// 把"键盘事件"翻译成"消息"
fn handle_key(key: KeyEvent) -> Option<Msg> {
    if key.kind != KeyEventKind::Press { return None; }
    match key.code {
        KeyCode::Char('+') | KeyCode::Char('=') => Some(Msg::Increment),
        KeyCode::Char('-')                      => Some(Msg::Decrement),
        KeyCode::Char('r')                      => Some(Msg::Reset),
        KeyCode::Char('q') | KeyCode::Esc       => Some(Msg::Quit),
        _ => None,
    }
}
```

主循环：

```rust
let mut model = Model::new();
while !model.quit {
    terminal.draw(|f| view(&model, f))?;
    if event::poll(Duration::from_millis(100))? {
        if let Event::Key(k) = event::read()? {
            if let Some(msg) = handle_key(k) {
                update(&mut model, msg);
            }
        }
    }
}
```

是不是结构清楚很多？关键好处：

- `update` 是纯函数，**容易写单元测试**（"给定 Msg::Increment，counter 应该变成 +1"）。
- `view` 也是纯函数，**容易做快照测试**（"给定 counter=5，渲染结果应该包含字符串 'Counter = 5'"）。
- 业务复杂时再扩消息种类，不会动到 view。

## 10.3 把多页签 / 模态 / 弹窗装进同一个 Model

复杂应用通常长这样：

```rust
enum Mode { Browse, Edit, Search, Confirm }

struct AppState {
    mode:        Mode,
    tab:         Tab,
    tab_index:   usize,
    files:       Vec<FileEntry>,
    file_state:  ListState,
    search_input: tui_input::Input,
    confirm_msg: Option<String>,
    error:       Option<String>,
    quit:        bool,
}
```

要点：

- **状态扁平化**：能放顶层就放顶层，少嵌套。
- **互斥 UI 用枚举表达**：例如 `mode` 决定主交互模式。
- **空状态用 Option**：`error: Option<String>`、`confirm_msg: Option<String>`，None 表示"现在没有"。

## 10.4 消息也能有层次

随消息变多，扁平 enum 会变得很臃肿。可以分组：

```rust
enum Msg {
    Browse(BrowseMsg),
    Edit(EditMsg),
    Search(SearchMsg),
    Global(GlobalMsg),
}

enum BrowseMsg { Up, Down, Open, Delete }
enum EditMsg   { Char(char), Backspace, Save }
enum SearchMsg { Char(char), Submit, Cancel }
enum GlobalMsg { Quit, ToggleHelp }

fn update(model: &mut AppState, msg: Msg) {
    match msg {
        Msg::Browse(m) => update_browse(model, m),
        Msg::Edit(m)   => update_edit(model, m),
        Msg::Search(m) => update_search(model, m),
        Msg::Global(m) => update_global(model, m),
    }
}
```

这样 `update` 主函数只是分发器，实际逻辑分到各小函数里。

## 10.5 Command（副作用）怎么办？

纯函数 update 解决了"改状态"的问题。可如果消息要触发"网络请求"、"读文件"、"延时执行"这些副作用怎么办？

Elm 的回答是 **Command**：

```rust
enum Cmd {
    None,
    Fetch(reqwest::Url),
    SaveFile(PathBuf, String),
    Delay(Duration, Msg),
    Batch(Vec<Cmd>),
}

fn update(model: &mut Model, msg: Msg) -> Cmd {
    match msg {
        Msg::Save => {
            model.saving = true;
            Cmd::SaveFile(model.path.clone(), model.content.clone())
        }
        Msg::Saved => {
            model.saving = false;
            Cmd::None
        }
        ...
    }
}
```

主循环把 `Cmd` 派发给一个执行器（runtime），执行器在合适的时机产生新的 `Msg` 喂回 update：

```text
                ┌─────────┐
   event ────▶  │ update  │ ──▶ Cmd ──▶ runtime ──▶ Msg ──▶ update ...
                └─────────┘
                     │
                     ▼
                  new model
                     │
                     ▼
                   view
```

第 11 章异步会把这套实际跑起来——用 `tokio::spawn` 执行命令，用 `mpsc::Sender<Msg>` 把结果送回主循环。

## 10.6 Action vs Msg：另一种命名约定

社区 Ratatui 项目（如 `ratatui-async-template`）经常用 `Action` 替代 `Msg`：

```rust
pub enum Action {
    Tick,
    Render,
    Quit,
    KeyPress(KeyEvent),
    Resize(u16, u16),
    Custom(AppAction),
}
```

含义一样，习惯随你。本书后续我们会用 `Action`。

## 10.7 一个完整的"分模块"项目骨架

到了千行规模我推荐这样组织目录：

```text
src/
├── main.rs            // 入口：装 panic hook、启动 runtime
├── tui.rs             // init_terminal / restore_terminal / 事件 channel
├── app.rs             // App 结构体 + 主循环
├── action.rs          // Action / Msg 枚举
├── components/        // 每个"页面"或"组件"是一个文件
│   ├── mod.rs
│   ├── home.rs
│   ├── search.rs
│   └── help_popup.rs
├── theme.rs           // 第 8 章的 Theme
├── config.rs          // serde + dirs，配置文件
├── error.rs           // 自定义错误
└── lib.rs             // 重新导出
```

`Component` trait（社区 idiom）：

```rust
pub trait Component {
    fn handle_event(&mut self, event: &Event) -> Option<Action> { None }
    fn update(&mut self, action: Action) -> Option<Action> { None }
    fn draw(&mut self, frame: &mut Frame, area: Rect);
}
```

主 App 持有一个 `Vec<Box<dyn Component>>`，把事件 / action 沿着列表传递。这个模式我们会在第 15 章项目里实际用到。

## 10.8 为什么要这么麻烦？

如果你只写小工具，按上一章的"事件 → match → 改状态 → 重绘"足够了。但**当你将来想给 TUI 加单元测试、支持多页签、做异步、想替换主题**——这些需求用 ad-hoc 写法很快会变成意大利面。MVU 把这些事变得可控：

- update 是纯函数 → 可测试。
- view 是纯函数 → 可测试 + 快照。
- 副作用集中在 runtime → 替换网络 / IO 实现就能 mock。
- 消息流是显式的 → 调试时打印 Action 流即可还原行为。

## 10.9 本章小结

- Ratatui 立即模式天然契合 Elm MVU 模式。
- 用 `Model + View + Update` 组织代码，update 写成纯函数。
- 用 `Cmd` / `Action` 显式表达副作用与消息。
- 中等以上规模项目按"main / tui / app / action / components / theme / config"分模块。
- 这套架构不是"高级技巧"，而是为后面**异步**与**测试**做准备。

## 练习

1. 把第 4 章计数器小程序重构成 Model/View/Update 三个独立函数，写一个 `#[test]` 验证 `update(&mut model, Msg::Increment)` 后 `model.counter` 增加。
2. 设计一个"两页签切换"的 Action 枚举，画出该 enum 的所有变体。
3. 阅读 [ratatui-async-template](https://github.com/ratatui-org/ratatui-async-template) 的源码，找出它如何把 crossterm 事件转成 `Action` 并送到主循环。
