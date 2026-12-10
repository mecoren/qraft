//! 启动期基础设施：日志、窗口、数据目录、单实例。
//!
//! 这里只做进程级编排；任何业务规则都留在 `qraft-core` / `qraft-runtime`。

pub mod data_dir;
pub mod file_assoc;
pub mod forward;
pub mod link;
pub mod logging;
pub mod pending;
pub mod single_instance;
pub mod startup;
pub mod updater;
pub mod window;
