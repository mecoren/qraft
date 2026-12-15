# Local patch

Upstream `ratex-gpui` 0.4.2 depends on `gpui-pre` 0.3. gpui-kit 1.0 moved to the
official standalone `gpui` 0.3.0 crates, so this copy changes only the `gpui`
dependency in `Cargo.toml` to the official crate. Source is otherwise unmodified.

qraft depends on it with `default-features = false`, so the interactive `editor`
feature (which would need a full gpui API port) is not built; only the `render`
module is used.
