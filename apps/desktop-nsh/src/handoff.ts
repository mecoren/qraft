//! 工具间交接（handoff）：把一段文本预填到目标工具（剪贴板检测 / Send-to 菜单 / 命令面板共用）。

import { signal } from "nsh";

/** 文本比较的双栏槽位：left = 原始文本 A，right = 修改文本 B。 */
export type HandoffSide = "left" | "right";

export interface Handoff {
  toolId: string;
  text: string;
  side?: HandoffSide;
}

export const handoff = signal<Handoff | null>(null);

/** 写入待交接文本；目标工具打开（或再次激活）时消费。`side` 仅双栏目标使用。 */
export function requestHandoff(toolId: string, text: string, side?: HandoffSide): void {
  handoff.set(side ? { toolId, text, side } : { toolId, text });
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

/** 目标工具消费完整交接载荷（含 side；供文本比较这类双栏目标使用）。 */
export function consumeHandoffPayload(toolId: string): Handoff | null {
  const current = handoff();
  if (current && current.toolId === toolId) {
    handoff.set(null);
    return current;
  }
  return null;
}
