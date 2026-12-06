//! 壳层共用的纯 I/O 原语（不依赖任何 UI 框架）。
//!
//! - `fs_write`：原子写盘（配置 / 历史 / 文件快照共用：要么旧内容完整、
//!   要么新内容完整，避免回退路径上出现半截文件）。
//! - `text_encoding`：文本编码探测与转换（编辑器打开/保存共用）。
//! - `large_file`：大文件流式查看（行索引扫描 + 锚点式行窗口读取）。

pub mod fs_write;
pub mod large_file;
pub mod text_encoding;
