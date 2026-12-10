# desktop-rune

Qraft 桌面版，使用 [Rune](https://github.com/anomalyco/rune) + rune-kit 实现。

## 构建

Rune 为预发布框架，本包固定到本机 `D:\DevTools\project\rune-dev` 快照（与其
`[patch.crates-io]` 一致）。首次构建前确认该目录存在；`Cargo.lock` 入库保证可复现。

```bash
cd apps/desktop-rune
cargo run --release
cargo test
cargo clippy --all-targets -- -D warnings
```

## 无头验证

```bash
cargo run -- --snap ../../prd/rune-migration/evidence/welcome.png --scene welcome
cargo run -- --tree tree.json --frames 1
```

## 数据目录

偏好与历史写入 `%APPDATA%\cn.wait.qraft.rune\`，与 Tauri/GPUI 版的数据隔离。
