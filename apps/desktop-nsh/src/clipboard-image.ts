//! 剪贴板图片读取：把 `Clipboard.readImage()` 返回的本地 URL 读成字节。
//!
//! 这里不访问网络——URL 由 NSH 宿主在本地提供（与 `Image` 的 `src` 同源）；
//! 本地优先门禁（`scripts/check-nsh-parity.mjs`）仅放行本模块的 `fetch`。

import { Clipboard } from "nsh";

/** 读取系统剪贴板图片字节；剪贴板没有图片时返回 null。 */
export async function readClipboardImageBytes(): Promise<Uint8Array | null> {
  const image = await Clipboard.readImage();
  if (!image) return null;
  const response = await fetch(image.url);
  if (!response.ok) {
    throw new Error(`Clipboard image read failed: ${response.status}`);
  }
  return new Uint8Array(await response.arrayBuffer());
}

/** 字节转 base64（分块避免展开参数过多）。 */
export function bytesToBase64(bytes: Uint8Array): string {
  let binary = "";
  const chunkSize = 0x8000;
  for (let index = 0; index < bytes.length; index += chunkSize) {
    binary += String.fromCharCode(...bytes.subarray(index, index + chunkSize));
  }
  return btoa(binary);
}
