//! `plinth` 可执行文件的入口，程序的实现在 `plinth-app` 中。

// 不加时 Windows 每次启动 plinth 都会另开一个控制台窗口。
#![windows_subsystem = "windows"]

fn main() {
    plinth_app::run();
}
