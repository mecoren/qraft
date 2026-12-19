#!/usr/bin/env node
/**
 * 多壳（Tauri / GPUI / Rune / NSH）外部验证门禁：把 `docs/three-shell-external-validation.md` 第 0 节
 * 变成可复跑检查，避免“未执行”被写成“已对齐”。
 *
 * 检查项：
 *   1. 每个预期 id 都有且只有一个状态行；
 *   2. 状态只允许 PASS / FAIL / BLOCKED；
 *   3. PASS 必须指向存在的证据文件；FAIL / BLOCKED 必须有原因；
 *   4. 存在非 PASS 项时，README / 对比报告 / 发布清单不得出现肯定性对齐声明。
 *
 * 用法：
 *   node scripts/check-three-shell-external.mjs               # 结构 + 声明检查
 *   node scripts/check-three-shell-external.mjs --require-pass # 任一项未 PASS 即失败
 */
import { existsSync, readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const DOC = "docs/three-shell-external-validation.md";
const EXPECTED = [
  "win-authenticode",
  "win-updater",
  "mac-notarize",
  "gpui-mac-linux",
  "rune-mac-linux",
  "nvda-tauri",
  "nvda-gpui",
  "ime-gpui",
  "nvda-rune",
  "ime-rune",
  "nvda-nsh",
  "ime-nsh",
  "nsh-release-closure",
];
const STATUS = new Set(["PASS", "FAIL", "BLOCKED"]);
const CLAIM_FILES = [
  "README.md",
  "docs/three-shell-comparison.md",
  "docs/release-checklist.md",
];
const CLAIMS = [
  { re: /(?:已|均已|全部)(?:实现|完成)?全面对齐/g, label: "全面对齐" },
  { re: /(?:已|均已|全部)(?:实现|完成)?可访问性对齐/g, label: "可访问性对齐" },
  { re: /(?:三平台|macOS\/Linux)(?:均|已)验证/g, label: "三平台已验证" },
  { re: /(?:签名|公证)(?:已)?验证通过/g, label: "签名/公证已验证" },
  { re: /已通过(?:NVDA|无障碍)验收/g, label: "无障碍验收通过" },
];

const requirePass = process.argv.includes("--require-pass");
const errors = [];
const statuses = new Map();

const docText = readFileSync(resolve(ROOT, DOC), "utf8");
const sectionMatch = docText.match(/^## 0\..*$([\s\S]*?)^## 1\./m);
if (!sectionMatch) {
  errors.push(`${DOC}: 缺少「## 0. 机器可读状态」小节`);
} else {
  for (const line of sectionMatch[1].split("\n")) {
    if (!line.startsWith("|")) continue;
    const cells = line
      .split("|")
      .slice(1, -1)
      .map((cell) => cell.trim());
    if (cells.length < 5) continue;
    const [id, scope, status, evidence, reason] = cells;
    if (!/^[a-z][a-z0-9-]+$/.test(id) || !STATUS.has(status)) continue;
    if (statuses.has(id)) {
      errors.push(`${DOC}: id 重复：${id}`);
      continue;
    }
    statuses.set(id, { scope, status, evidence, reason });
  }
}

for (const id of EXPECTED) {
  const row = statuses.get(id);
  if (!row) {
    errors.push(`${DOC}: 缺少状态行 ${id}`);
    continue;
  }
  if (row.status === "PASS") {
    const evidence = row.evidence.replaceAll("`", "").trim();
    if (!evidence || evidence === "—") {
      errors.push(`${id}: PASS 缺少证据文件`);
    } else if (!existsSync(resolve(ROOT, evidence))) {
      errors.push(`${id}: 证据文件不存在：${evidence}`);
    }
  } else if (!row.reason || row.reason === "—") {
    errors.push(`${id}: ${row.status} 必须写明原因 / 外部条件`);
  }
}

const blocked = [...statuses.entries()].filter(
  ([, row]) => row.status !== "PASS",
);
if (blocked.length > 0) {
  for (const file of CLAIM_FILES) {
    const path = resolve(ROOT, file);
    if (!existsSync(path)) continue;
    const lines = readFileSync(path, "utf8").split("\n");
    lines.forEach((line, index) => {
      for (const { re, label } of CLAIMS) {
        re.lastIndex = 0;
        if (re.test(line)) {
          errors.push(
            `${file}:${index + 1}: 外部验证未通过却出现“${label}”：${line.trim()}`,
          );
        }
      }
    });
  }
}

if (requirePass && blocked.length > 0) {
  errors.push(`--require-pass：仍有 ${blocked.length} 项未 PASS`);
}

for (const [id, row] of statuses) {
  console.log(`${row.status.padEnd(7)} ${id.padEnd(16)} ${row.scope}`);
}
console.log(
  `外部验证：PASS ${statuses.size - blocked.length} / FAIL+BLOCKED ${blocked.length} / 共 ${EXPECTED.length}`,
);

if (errors.length > 0) {
  console.error("\n门禁失败：");
  for (const error of errors) console.error(`- ${error}`);
  process.exit(1);
}
console.log("外部验证门禁：状态与声明一致 ✓");
