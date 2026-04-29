//! 项目里所有 UI 组件。
//!
//! 每个文件是一个"功能块"——内部用内置 widget 拼装，
//! 对外暴露一个 `render(...)` 函数。这是中等规模 TUI 推荐的组织方式
//! （第 12 章 §12.3 复合组件那节）。

pub mod header;
pub mod proc_table;
