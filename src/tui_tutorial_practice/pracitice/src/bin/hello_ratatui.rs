use std::io::stdout;

use crossterm::{
    execute,
    terminal::{disable_raw_mode, enable_raw_mode},
};
use ratatui::{
    Terminal,
    prelude::{Backend, CrosstermBackend},
    widgets::{Block, Paragraph},
};

fn main() -> std::io::Result<()> {
    color_eyre::install().expect("Failed to install");
    //准备终端
    //把终端切到原始模式，按键不再回显、不缓冲（参见第 2 章）。
    enable_raw_mode()?;
    //进入备用屏。execute! 是 crossterm 提供的宏，等价于先 queue! 再 flush，发送一组命令到 stdout。
    execute!(stdout(), crossterm::terminal::EnterAlternateScreen)?;
    //创建一个 Ratatui 终端实例，使用 Crossterm 作为后端。
    //Terminal 是 Ratatui 的核心句柄，内部持有两份 buffer（“上一帧“和“当前帧”），渲染时只把变化的格子写到终端，避免闪烁
    let mut terminal = Terminal::new(CrosstermBackend::new(stdout()))?;

    //2. 进入应用主循环
    let result = run_app(&mut terminal);

    //3. 恢复终端
    disable_raw_mode()?;
    execute!(stdout(), crossterm::terminal::LeaveAlternateScreen)?;

    result
}

fn run_app<B: Backend>(terminal: &mut Terminal<B>) -> std::io::Result<()> {
    loop {
        //绘制一帧
        //draw 接收一个闭包，闭包的参数 frame 就是“当前帧“。
        //我们在闭包里调用 frame.render_widget(...) 描述这一帧的内容。退出闭包后 Ratatui 会做差异比较并写入终端。
        terminal
            .draw(|frame| {
                let area = frame.area();
                //Block 是一个“装饰性容器“，提供边框和标题。
                // Paragraph 是一个文本 widget，可以装一个 Block 作为外框。
                // render_widget(widget, area) 让 widget 在指定区域里画出来。area 这里是整块屏幕。

                let block = Block::bordered().title("Hello,Ratatui! ");
                let para = Paragraph::new("按q退出").block(block);
                frame.render_widget(para, area);
            })
            .unwrap();

        //处理输入
        if let crossterm::event::Event::Key(key) = crossterm::event::read()? {
            if key.code == crossterm::event::KeyCode::Char('q') {
                break;
            }
        }
    }
    Ok(())
}
