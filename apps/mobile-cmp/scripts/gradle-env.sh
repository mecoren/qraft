#!/usr/bin/env bash
# 解析可用 JDK（17+）并导出给 Gradle。
# Gradle 9 要求 JVM 17+；本机 JAVA_HOME 可能指向旧 JDK，因此优先校验 JAVA_HOME，
# 不可用时回退到 PATH 上的 java，避免开发机环境配置直接阻断构建。

java_major() {
  local java_bin="$1"
  [[ -x "$java_bin" ]] || return 1
  local version
  version="$("$java_bin" -version 2>&1 | sed -nE 's/.*version "([^"]+)".*/\1/p' | head -1)"
  [[ -n "$version" ]] || return 1
  case "$version" in
    1.*) version="${version#1.}" ;;
  esac
  printf '%s\n' "${version%%.*}"
}

resolve_gradle_jdk() {
  if [[ -n "${JAVA_HOME:-}" ]]; then
    local major
    major="$(java_major "$JAVA_HOME/bin/java" 2>/dev/null || true)"
    if [[ -n "$major" && "$major" -ge 17 ]]; then
      return 0
    fi
    echo "gradle-env: JAVA_HOME=$JAVA_HOME 不是 JDK 17+，尝试回退到 PATH 上的 java" >&2
  fi

  local java_bin
  java_bin="$(command -v java 2>/dev/null || true)"
  if [[ -z "$java_bin" ]]; then
    echo "gradle-env: 未找到 JDK 17+，请安装 JDK 21 或设置 JAVA_HOME" >&2
    return 1
  fi

  local major
  major="$(java_major "$java_bin" 2>/dev/null || true)"
  if [[ -z "$major" || "$major" -lt 17 ]]; then
    echo "gradle-env: PATH 上的 java 版本过低（需要 17+），请设置 JAVA_HOME 指向 JDK 21" >&2
    return 1
  fi

  unset JAVA_HOME
  local bin_dir
  bin_dir="$(cd "$(dirname "$java_bin")" && pwd)"
  export PATH="$bin_dir:$PATH"
}

resolve_gradle_jdk
export GRADLE="${GRADLE_CMD:-./gradlew}"
