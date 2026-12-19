//! 工具间交接（handoff）：把一段文本预填到目标工具（剪贴板检测 / Send-to 菜单 / 命令面板共用）。

import { signal } from "nsh";

export interface Handoff {
  toolId: string;
  text: string;
}

export const handoff = signal<Handoff | null>(null);

/** 写入待交接文本；目标工具打开（或再次激活）时消费。 */
export function requestHandoff(toolId: string, text: string): void {
  handoff.set({ toolId, text });
}

/** 目标工具消费交接文本（仅当 toolId 匹配；不匹配时保留给其它工具）。 */
export function consumeHandoff(toolId: string): string | null {
  const current = handoff();
  if (current && current.toolId === toolId) {
    handoff.set(null);
    return current.text;
  }
  return null;
}
