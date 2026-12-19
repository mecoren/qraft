//! 剪贴板内容 → 建议工具 的本地启发式探测（Smart Detection）。
//!
//! 与 Tauri `apps/desktop-tauri/src/lib/clipboard-detect.ts` 同口径：纯函数、零网络、零副作用；
//! 仅在设置开启智能检测后由壳层读取剪贴板并调用（Premium 高置信优先，最多 3 条）。

export interface DetectionResult {
  toolId: string;
  /** 命中原因（i18n 键名） */
  reason: string;
}

const MAX_INPUT_CHARS = 65_536;
const MAX_RESULTS = 3;

function looksLikeJwt(text: string): boolean {
  return /^eyJ[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]*$/.test(text);
}

function looksLikeBase64(text: string): boolean {
  if (!/^[A-Za-z0-9+/]+={0,2}$/.test(text)) return false;
  if (text.length < 20 || text.length % 4 !== 0) return false;
  if (!/[A-Z]/.test(text) && !/[0-9+/]/.test(text)) return false;
  return true;
}

function looksLikeUrlEncoded(text: string): boolean {
  const matches = text.match(/%[0-9A-Fa-f]{2}/g) ?? [];
  return matches.length >= 2;
}

function isProbablyJson(text: string): boolean {
  if (!/^[[{]/.test(text) || !/[\]}]$/.test(text)) return false;
  try {
    JSON.parse(text);
    return true;
  } catch {
    return false;
  }
}

function looksLikeUrl(text: string): boolean {
  if (/\s/.test(text)) return false;
  try {
    const url = new URL(text);
    return url.protocol === "http:" || url.protocol === "https:";
  } catch {
    return false;
  }
}

function looksLikeTimestamp(text: string): boolean {
  return /^\d{10}$/.test(text) || /^\d{13}$/.test(text);
}

function looksLikeHash(text: string): boolean {
  if (!/^[0-9a-f]+$/i.test(text)) return false;
  return [32, 40, 56, 64, 96, 128].includes(text.length);
}

const PREMIUM_TOOLS = new Set([
  "certificate_decoder",
  "public_key_decoder",
  "jwt_parser",
  "timestamp_converter",
  "hash_calculator",
]);

/** 对剪贴板原文做类型探测，返回建议工具（置信度降序，至多 3 条）。 */
export function detectClipboardTools(raw: string): DetectionResult[] {
  if (typeof raw !== "string") return [];
  const text = raw.trim();
  if (!text || text.length > MAX_INPUT_CHARS) return [];

  const results: DetectionResult[] = [];
  if (/^-----BEGIN CERTIFICATE-----/.test(text)) {
    results.push({ toolId: "certificate_decoder", reason: "chrome.detect.reason_pem" });
  }
  if (/^-----BEGIN (RSA )?(PUBLIC|PRIVATE) KEY-----/.test(text)) {
    results.push({ toolId: "public_key_decoder", reason: "chrome.detect.reason_key_pem" });
  }
  if (looksLikeJwt(text)) {
    results.push({ toolId: "jwt_parser", reason: "chrome.detect.reason_jwt" });
  }
  if (looksLikeTimestamp(text)) {
    results.push({ toolId: "timestamp_converter", reason: "chrome.detect.reason_timestamp" });
  }
  if (looksLikeHash(text)) {
    results.push({ toolId: "hash_calculator", reason: "chrome.detect.reason_hash" });
  }
  if (looksLikeUrl(text)) {
    results.push({ toolId: "qrcode_tool", reason: "chrome.detect.reason_url" });
  }
  if (isProbablyJson(text)) {
    results.push({ toolId: "json_formatter", reason: "chrome.detect.reason_json" });
  }
  if (looksLikeBase64(text)) {
    results.push({ toolId: "base64_codec", reason: "chrome.detect.reason_base64" });
  }
  if (looksLikeUrlEncoded(text)) {
    results.push({ toolId: "json_minifier", reason: "chrome.detect.reason_url_encoded" });
  }

  const premium = results.filter((item) => PREMIUM_TOOLS.has(item.toolId));
  const standard = results.filter((item) => !PREMIUM_TOOLS.has(item.toolId));
  return [...premium, ...standard].slice(0, MAX_RESULTS);
}
