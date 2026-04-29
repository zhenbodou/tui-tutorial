fn main() {
    // \x1b[31m = 红色前景色
    // \x1b[0m  = 重置所有样式
    println!("\x1b[31m这一行是红色的\x1b[0m");

    // \x1b[2J  = 清屏
    // \x1b[H   = 把光标移到左上角
    print!("\x1b[2J\x1b[H");

    // 在 (5, 10) 位置打印一段文字
    // \x1b[<row>;<col>H 移动光标到指定位置
    print!("\x1b[5;10H你好，TUI 世界！");
}
