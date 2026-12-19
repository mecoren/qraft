#!/usr/bin/env node
/**
 * Tauri 长会话 RSS 探针。
 *
 * 通过 WebView2 远程调试（CDP）驱动真实 release 窗口：在欢迎页与多个工具页之间
 * 反复切换（触发 keepalive 加权 LRU 挂载/淘汰），每轮后采样根进程 + 全部后代的
 * WorkingSet，输出 `dist/tauri-long-session.json`。
 *
 * 用法：
 *   node scripts/tauri-long-session.mjs
 *   node scripts/tauri-long-session.mjs --cycles 3 --out dist/tauri-long-session.json
 *
 * 说明：WebView2 使用独立 user-data-folder、Rust 路径用独立 identifier，
 * 不触碰正式用户数据；需要本机 release 构建 `apps/desktop-tauri/src-tauri/target/release/qraft.exe`。
 */
import { spawn, spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const args = new Map();
for (let index = 2; index < process.argv.length; index += 1) {
  const key = process.argv[index];
  if (key.startsWith('--')) {
    const value = process.argv[index + 1];
    args.set(key.slice(2), value && !value.startsWith('--') ? (index += 1, value) : 'true');
  }
}
const exe = resolve(
  ROOT,
  args.get('exe') ?? 'apps/desktop-tauri/src-tauri/target/release/qraft.exe',
);
const cycles = Number(args.get('cycles') ?? 2);
const port = Number(args.get('port') ?? 9444);
const outPath = resolve(ROOT, args.get('out') ?? 'dist/tauri-long-session.json');
const identifier = 'cn.wait.qraft.longsession';
const profile = mkdtempSync(join(tmpdir(), 'qraft-long-session-'));

const toolKeywords = [
  '文本编辑器',
  'JSON 格式化',
  'Base64',
  'Markdown 编辑器',
  'PDF 编辑器',
  'Office',
  '正则表达式',
  '图片',
  '二维码',
  '哈希',
  'SQL 格式化',
  '文本比较',
];

const delay = (ms) => new Promise((resolvePromise) => setTimeout(resolvePromise, ms));

function processTreeStats(pid) {
  const script = [
    `$rootId=${pid};`,
    '$all=@(Get-CimInstance Win32_Process | Select-Object ProcessId,ParentProcessId);',
    '$ids=@($rootId);$changed=$true;',
    'while($changed){$changed=$false;foreach($item in $all){',
    '$parent=[int]$item.ParentProcessId;$child=[int]$item.ProcessId;',
    'if(($ids -contains $parent) -and -not ($ids -contains $child)){$ids+=$child;$changed=$true}}};',
    '$rss=[uint64]0;$cpu=0.0;',
    'foreach($id in $ids){$p=Get-Process -Id $id -ErrorAction SilentlyContinue;',
    'if($p){$rss+=[uint64]$p.WorkingSet64;$cpu+=$p.TotalProcessorTime.TotalSeconds}};',
    "[pscustomobject]@{rssMb=[math]::Round($rss/1MB,2);processCount=$ids.Count;cpuSeconds=[math]::Round($cpu,2)}|ConvertTo-Json -Compress",
  ].join(' ');
  const result = spawnSync('powershell', ['-NoProfile', '-Command', script], {
    encoding: 'utf8',
  });
  if (result.status !== 0) throw new Error(`process tree probe failed: ${result.stderr}`);
  return JSON.parse(result.stdout.trim());
}

async function findTarget() {
  for (let attempt = 0; attempt < 80; attempt += 1) {
    try {
      const response = await fetch(`http://127.0.0.1:${port}/json`);
      const targets = await response.json();
      const page = targets.find(
        (target) => target.type === 'page' && target.url.startsWith('http://tauri.localhost'),
      );
      if (page?.webSocketDebuggerUrl) return page;
    } catch {
      // WebView2 尚未就绪，继续轮询。
    }
    await delay(250);
  }
  throw new Error('WebView2 DevTools target not found');
}

const child = spawn(exe, [], {
  cwd: ROOT,
  env: {
    ...process.env,
    QRAFT_APP_IDENTIFIER: identifier,
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}`,
    WEBVIEW2_USER_DATA_FOLDER: profile,
  },
  stdio: 'ignore',
});

let ws;
let nextId = 1;
const pending = new Map();

function send(method, params = {}) {
  const id = nextId;
  nextId += 1;
  return new Promise((resolvePromise, reject) => {
    pending.set(id, { resolve: resolvePromise, reject });
    ws.send(JSON.stringify({ id, method, params }));
  });
}

async function evaluate(expression) {
  const response = await send('Runtime.evaluate', {
    expression,
    awaitPromise: true,
    returnByValue: true,
  });
  if (response.result?.exceptionDetails) {
    throw new Error(response.result.exceptionDetails.text ?? 'CDP evaluate failed');
  }
  return response.result?.result?.value;
}

async function openTool(keyword) {
  const expression = `(async () => {
    const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
    const welcome = document.querySelector('[data-testid="nav-all-tools"]');
    if (welcome) { welcome.click(); await sleep(280); }
    const buttons = [...document.querySelectorAll('button[title]')];
    const target = buttons.find((button) => button.title.includes(${JSON.stringify(keyword)}));
    if (!target) return { opened: false, titles: buttons.map((button) => button.title).slice(0, 80) };
    target.click();
    await sleep(900);
    return { opened: true, title: target.title };
  })()`;
  return evaluate(expression);
}

async function mountedTools() {
  return evaluate(
    `[...document.querySelectorAll('[data-tool-id]')].map((node) => node.getAttribute('data-tool-id'))`,
  );
}

let exitCode = 0;
try {
  const target = await findTarget();
  ws = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((resolvePromise, reject) => {
    ws.addEventListener('open', resolvePromise, { once: true });
    ws.addEventListener('error', reject, { once: true });
  });
  ws.addEventListener('message', (event) => {
    const message = JSON.parse(event.data);
    if (message.id && pending.has(message.id)) {
      pending.get(message.id).resolve(message);
      pending.delete(message.id);
    }
  });
  await send('Runtime.enable');

  for (let attempt = 0; attempt < 60; attempt += 1) {
    const ready = await evaluate(`!!document.querySelector('[data-testid="sidebar"]')`);
    if (ready) break;
    await delay(250);
  }
  await delay(2000);

  const baseline = processTreeStats(child.pid);
  const samples = [];
  const opened = [];
  for (let cycle = 1; cycle <= cycles; cycle += 1) {
    for (const keyword of toolKeywords) {
      const result = await openTool(keyword);
      if (!result?.opened) {
        console.warn(`未找到工具卡片：${keyword}`);
        if (Array.isArray(result?.titles)) {
          console.warn(`可用标题示例：${result.titles.slice(0, 8).join(' | ')}`);
        }
      } else {
        opened.push(result.title);
      }
    }
    await delay(1200);
    const stats = processTreeStats(child.pid);
    const mounted = await mountedTools();
    samples.push({ cycle, ...stats, mountedCount: mounted.length, mounted });
    console.log(
      `cycle ${cycle}: rssTree=${stats.rssMb}MB procs=${stats.processCount} mounted=${mounted.length}`,
    );
  }

  const result = {
    measuredAt: new Date().toISOString(),
    exe,
    cycles,
    baseline,
    samples,
    openedCount: opened.length,
    uniqueOpened: [...new Set(opened)].length,
  };
  mkdirSync(dirname(outPath), { recursive: true });
  writeFileSync(outPath, `${JSON.stringify(result, null, 2)}\n`, 'utf8');
  console.log(`written ${outPath}`);
  console.log(
    `baseline=${baseline.rssMb}MB → final=${samples.at(-1)?.rssMb ?? 'n/a'}MB`,
  );
} catch (error) {
  console.error(error instanceof Error ? error.stack : error);
  exitCode = 1;
} finally {
  try {
    ws?.close();
  } catch {
    // ignore
  }
  spawnSync('taskkill', ['/PID', String(child.pid), '/T', '/F'], { stdio: 'ignore' });
  await delay(500);
  spawnSync(
    'powershell',
    [
      '-NoProfile',
      '-Command',
      `Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" | Where-Object { $_.CommandLine -like '*${profile.replaceAll('\\', '\\\\')}*' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }`,
    ],
    { stdio: 'ignore' },
  );
  await delay(1500);
  try {
    rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 300 });
  } catch (error) {
    console.warn(`临时 WebView2 配置目录稍后可手动清理：${profile}（${error.code}）`);
  }
  process.exit(exitCode);
}
