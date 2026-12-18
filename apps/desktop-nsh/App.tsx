import { mount } from "nsh";
import { Window } from "nsh/desktop";

import { App } from "./src/shell";

// 桌面端：主窗口（窗口尺寸 / 隐藏标题栏 / 单实例由 nsh.json 提供）。
mount(() => (
  <Window id="main">
    <App />
  </Window>
));
