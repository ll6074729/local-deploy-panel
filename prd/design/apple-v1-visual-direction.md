# LDP · Apple HIG 视觉方向 v1

> 产品：LDP（Local Deploy Panel），Tauri 2 + Vue 3 桌面端开发者工具
> 平台：macOS（原生窗口，非网页营销页）
> 版本：apple-v1 · 2026-12-04
> 上游：v2「精密工作台」方案（`v2-design-spec.md` / `v2-ui-prototype.html`）
> 本文范围：**仅视觉方向**（判断 / 色彩 / 字体 / 材质 / 布局 / 组件视觉 / 图标 / 动效 / 与 v2 差异）。体验流程与前端实现由后续阶段承接。

---

## 0. 结论摘要

**一句话判断**：把 LDP 从「一张精心绘制的网页仪表盘」改回「一台 macOS 原生工具」——用 Apple 的系统语义色、SF 字体尺度、8pt 网格、单一 52px 工具栏和克制的 material 取代 v2 的自创暖纸语言，但**完整保留 v2 的信息架构与 LDP 三条铁律**。

五条视觉原则（后续所有决策以此裁决）：

| # | 原则 | 可判定的约束 |
|---|---|---|
| 01 | **遵循系统，而非模仿系统** | 用系统语义色与原生控件尺度；不照搬 iOS 的大标题折叠、底部标签栏、44pt 触控热区 |
| 02 | **状态仍是主语** | 语义色只承载状态；accent 只承载交互与选中；两者永不互换 |
| 03 | **深度靠层级，不靠材质堆叠** | 只有标题栏/侧栏可用 material，其余实色；阴影只属于浮层 |
| 04 | **密度是工具的本分，留白是 Apple 的分寸** | 表格行 36px、组间距 16px、区块间距 24px；不做「卡片套卡片」 |
| 05 | **不装饰状态** | 移除 v2 的仪器刻度线等纯装饰指纹；把识别性交给状态字形与等宽数据 |

---

## 1. 设计判断

### 1.1 HIG 三原则映射到开发者桌面工具

| Apple 原则 | 在 LDP 的含义 | 具体落点 | 明确不做 |
|---|---|---|---|
| **Clarity 清晰** | 一眼看清「现在什么状态、 Daten 是多少、我点哪里」 | 正文 ≥13px；状态 = 颜色 + 字形 + 文字；路径/版本/IP/耗时/日志全部 SF Mono + `tabular-nums`；1px hairline 分隔；`:focus-visible` 3px 焦点环 | 不用 10px 承载关键信息；不把版本号折叠进 tooltip；不用纯色相区分失败与回滚 |
| **Deference 服从** | 界面退到内容与状态之后 | 中性实色表面占 95% 面积；accent 仅出现在主按钮、选中项、焦点环；状态色仅出现在徽标/进度/告警条；去掉 v2 的刻度线与装饰圆环 | 不用渐变背景、霓虹光晕、紫蓝撞色；不在导航栏图标上着色状态色 |
| **Depth 层次** | 层级可感知但不喧宾夺主 | 标题栏/侧栏用一层轻量 material；Sheet / 对话框 / 浮标用双层阴影；内容平面无阴影；同一层级只用背景明度差 + 1px hairline | 不做多层毛玻璃叠加；不在状态卡上用半透明；不让浮层模糊污染状态色 |

### 1.2 遵循清单（Apple 约定，直接采用）

- 系统语义色体系与命名：`systemBackground` / `secondarySystemBackground` / `label` / `secondaryLabel` / `separator` / `systemFill` 四级。
- 深/浅双主题同源令牌；跟随系统外观，可在设置内覆盖为始终浅色 / 始终深色 / 跟随系统。
- SF Pro（Display 用于大标题、Text 用于正文）+ SF Mono（技术数据）；中文回退 PingFang SC。
- macOS 原生尺度：Traffic Lights + 标题 + 工具合并为一条 52px 栏；source list 侧栏；Segmented Control 做互斥视图切换；Switch 用系统绿色轨道；Sheet 做模态确认。
- 8pt 网格；Retina hairline 分隔线；圆角按「窗口 > 分组 > 控件」递减。
- 键盘优先、3px 焦点环、Esc 关闭、模态焦点锁定、VoiceOver 标签、`prefers-reduced-motion`。
- 破坏性确认的默认按钮是**最不破坏的那个**（取消），与 LDP 铁律一致。

### 1.3 克制清单（不要 iOS 化、不要过度 Apple）

| 不要 | 原因 | 替代做法 |
|---|---|---|
| 大标题滚动折叠 / 底部 Tab Bar | 这是 iOS 模式，桌面工具没有拇指操作 | 固定 52px 工具栏 + 常驻左侧 source list |
| 44pt 触控热区 | 桌面指针精度高，44pt 会把 36px 表格撑成 72px | 图标按钮 28×28、最小可点 28px，靠焦点环保证可达 |
| 满屏毛玻璃 / 侧栏强 vibrancy | 状态色会随壁纸变色，违背「状态是主语」 | material 只给标题栏，侧栏默认实色（见 §4.1） |
| iOS 健康 App 式发光圆环 | 「仪表盘感」会盖住状态本身 | 磁盘水位改为 4px 线性水位条；数字保留等宽 |
| 万物圆角 16px+ / 卡片阴影 | Apple 桌面控件圆角克制，阴影只属浮层 | 控件 6px、分组 10px、窗口/浮层 12px |
| 弹簧 / 回弹 / 缩放弹跳动效 | Apple 工具动效是「状态变化」而非「表演」 | 150–250ms ease-out / ease-in，无 overshoot |

### 1.4 三条铁律在 Apple 语境下的解释

1. **状态是主语**：语义色（`success/warning/danger/info`）只出现在状态徽标、阶段/步骤节点、进度填充和告警条。系统绿用于 Switch 开启态属于**控件状态**，不是部署状态，允许共存；但 Switch 不得出现在状态表格区域，避免语义混淆。
2. **技术数据等宽**：所有路径、命令、版本号、耗时、IP、哈希、日志、端口一律 `--font-mono` + `tabular-nums`；按钮文案与说明性中文一律 `--font-ui`，禁止混用。数字输入框（保留版本数、日志天数）按技术数据用等宽右对齐，但字号 ≥12px。
3. **危险操作可辨识**：危险按钮用 `danger` 描边 + 淡填充 + 600 字重（不只用红字），并满足「色 + 形 + 文」三维区分；确认 Sheet 中「取消」为 accent 填充默认按钮，Enter 触发取消，Esc 关闭；禁用态必须配可见原因文字（如「有引用，不可删除」），不得只靠 tooltip。

---

## 2. 色彩系统

### 2.1 命名与色相决策

- **交互主色选 systemIndigo，不选 systemBlue**：延续 v2 深钴蓝的品牌记忆，同时让「可点击/选中」(Indigo) 与「链接」(Blue) 与「信息/回滚」(Teal) 三者不打架。systemBlue 仅用于真正的 URL / 文档链接。
- **中性色不带暖调**：Apple 系统色是冷中性灰。v2 的纸黄/炭绿底色在此全部替换为系统灰阶，避免与 macOS 系统应用同屏时产生色温割裂。
- **状态色严格对齐 Apple 系统色**：success = systemGreen、warning = systemOrange（不用 systemYellow，黄色在 Apple 里偏"高亮/选择"）、danger = systemRed、info = systemTeal（避开 blue 的链接语义）。
- **文字用 fg 变体，填充用 solid 变体**：Apple 的 `#34C759` 直接写在白底上只有约 2.3:1，不可作正文。因此每个状态拆三层：`-solid`（圆点/进度填充）、`-fg`（文字/描边，已加深或提亮到 AA）、`-soft`（淡填充）。

### 2.2 中性色 / 表面（Light / Dark 完整令牌）

| 令牌 | Light | Dark | Apple 语义 | 用途 |
|---|---|---|---|---|
| `--color-bg` | `#FFFFFF` | `#000000` | systemBackground | 内容区底色、卡片底 |
| `--color-bg-secondary` | `#F2F2F7` | `#1C1C1E` | secondarySystemBackground | 侧栏、分组框、工具栏底、表格表头 |
| `--color-bg-tertiary` | `#FFFFFF` | `#2C2C2E` | tertiarySystemBackground | 浮层内次级块、Dark 下的输入底 |
| `--color-grouped-bg` | `#F2F2F7` | `#000000` | systemGroupedBackground | 设置页整页底（分组背景） |
| `--color-grouped-surface` | `#FFFFFF` | `#1C1C1E` | secondarySystemGroupedBackground | 设置页分组卡 |
| `--color-fill` | `rgba(120,120,128,.20)` ≈ `#D8D8DC` | `rgba(120,120,128,.36)` ≈ `#404044` | systemFill | 结构填充、进度轨道 |
| `--color-fill-2` | `rgba(120,120,128,.16)` ≈ `#DFDFE3` | `rgba(120,120,128,.32)` ≈ `#3B3B3F` | secondarySystemFill | 选中/悬停次级 |
| `--color-fill-3` | `rgba(120,120,128,.12)` ≈ `#E6E6E9` | `rgba(120,120,128,.20)` ≈ `#303034` | tertiarySystemFill | hover 行、未选 Segmented 底 |
| `--color-fill-4` | `rgba(120,120,128,.08)` ≈ `#ECECF0` | `rgba(120,120,128,.12)` ≈ `#27272A` | quaternarySystemFill | 极轻 hover、日志底 |
| `--color-label` | `#000000` | `#FFFFFF` | label | 标题、关键数据 |
| `--color-label-2` | `#6E6E73` | `#98989D` | secondaryLabel（60% 有效值） | 正文、表格副文 |
| `--color-label-3` | `#AEAEB2` | `#545458` | tertiaryLabel（30% 有效值） | 非关键元信息、占位符 |
| `--color-label-4` | `#C7C7CC` | `#3A3A3C` | quaternaryLabel（18% 有效值） | 极弱提示、禁用图标 |
| `--color-separator` | `rgba(60,60,67,.29)` ≈ `#C6C6C8` | `rgba(84,84,88,.65)` ≈ `#38383A` | separator | 1px hairline |
| `--color-separator-opaque` | `#C6C6C8` | `#38383A` | opaqueSeparator | 控件边框（不透明场景） |

对比度（近似）：`label` 21:1；`label-2` 浅 5.1:1 / 深 5.9:1（AA 通过）；`label-3` 浅 2.2:1（**仅非关键元信息**，与 LDP v1.4/v2 对 tertiary 的约束一致）/ 深 3.2:1（同样仅限元信息）；`separator` 约 1.5–1.6:1（非文字，靠间距辅助分组）。

### 2.3 交互色

| 令牌 | Light | Dark | 用途 |
|---|---|---|---|
| `--color-accent` | `#5856D6` (systemIndigo) | `#5E5CE6` | 主按钮填充、Switch? 否（Switch 用 systemGreen）、焦点环、进度填充、选中指示 |
| `--color-accent-text` | `#5856D6` | `#A29FFA` | 侧栏选中文字/图标、accent-on-soft 文本（Dark 下 `#5E5CE6` 直接作文字仅 3.4:1，必须用此变体） |
| `--color-accent-hover` | `#4A49BE` | `#6E6CF0` | 主按钮 hover |
| `--color-accent-pressed` | `#3E3DA3` | `#4240B8` | 主按钮按下 |
| `--color-accent-soft` | `rgba(88,86,214,.10)` ≈ `#EFEEFB` | `rgba(94,92,230,.18)` ≈ `#2B2A47` | 选中行/选中卡填充、回滚目标卡底 |
| `--color-accent-ring` | `rgba(88,86,214,.32)` | `rgba(94,92,230,.42)` | 3px 焦点环外圈 |
| `--color-accent-ink` | `#FFFFFF` | `#FFFFFF` | accent 填充上的文字（对 `#5856D6` 5.6:1、对 `#5E5CE6` 5.1:1，AA 通过） |
| `--color-link` | `#0062CC` | `#0A84FF` | 文档/URL 链接；Light 用加深蓝以满足 4.5:1，原生 systemBlue `#007AFF` 仅用于图标 |

### 2.4 语义状态色

| 状态 | 令牌 | Light | Dark | Apple 对应 | 用途 |
|---|---|---|---|---|---|
| 成功 | `--color-success-solid` | `#34C759` | `#30D158` | systemGreen | 完成圆点、已完成进度段、步骤 ✓ |
| | `--color-success-fg` | `#1E7B3F` | `#30D158` | 加深/系统绿 | 徽标文字与描边（浅底 5.3:1 / 深底 8.3:1） |
| | `--color-success-soft` | `rgba(52,199,89,.12)` ≈ `#EDF9F0` | `rgba(48,209,88,.16)` ≈ `#16301C` | — | 徽标淡底、结果卡底 |
| 注意 | `--color-warning-solid` | `#FF9500` | `#FF9F0A` | systemOrange | 生产标签圆点、告警条左线 |
| | `--color-warning-fg` | `#A85600` | `#FF9F0A` | 加深/系统橙 | 徽标文字（浅底 5.3:1 / 深底 8.3:1） |
| | `--color-warning-soft` | `rgba(255,149,0,.12)` ≈ `#FFF6E8` | `rgba(255,159,10,.16)` ≈ `#332911` | — | 待处理卡、磁盘告警条 |
| 失败 | `--color-danger-solid` | `#FF3B30` | `#FF453A` | systemRed | 失败圆点、失败进度段 |
| | `--color-danger-fg` | `#C02624` | `#FF453A` | 加深/系统红 | 危险按钮文字与描边、徽标文字（浅底 5.9:1 / 深底 5.0:1） |
| | `--color-danger-soft` | `rgba(255,59,48,.10)` ≈ `#FEF1F0` | `rgba(255,69,58,.16)` ≈ `#33201E` | — | 失败结果卡、危险按钮底 |
| 信息/回滚 | `--color-info-solid` | `#5AC8FA` | `#64D2FF` | systemTeal | 回滚节点、时间线 ↺ |
| | `--color-info-fg` | `#0B7285` | `#64D2FF` | 加深/系统青 | 回滚徽标文字（浅底 5.6:1 / 深底 10+:1） |
| | `--color-info-soft` | `rgba(90,200,250,.14)` ≈ `#EDF8FD` | `rgba(100,210,255,.16)` ≈ `#173039` | — | 回滚结果卡、回滚对照卡边 |
| 空闲/未开始 | `--color-idle-fg` | `#AEAEB2` | `#545458` | tertiaryLabel | `–` 字形、从未部署、跳过步骤 |
| | `--color-idle-soft` | `#F2F2F7` | `#2C2C2E` | secondary/tertiarySystemBackground | 空闲徽标底 |

**铁律检查**：`danger` 填充**不用于主按钮整块红底**（白字对 `#FF3B30` 仅约 3.5:1）；危险按钮统一用 `danger-fg` 描边 + `danger-soft` 淡填充 + 600 字重，既满足 Apple 对比度又比普通按钮「长得不一样」。所有状态徽标必须同时带字形与文字，色彩不是唯一通道。

### 2.5 高对比度适配

`@media (prefers-contrast: more)` 下：`--color-label` 保持纯黑/纯白；`--color-label-2` 提升为 `label`（`#000` / `#FFF`）；`--color-label-3` 提升为 `label-2`；`--color-separator` 换成 `--color-separator-opaque` 且宽度 1px；accent 文字统一用 `--color-accent-text`。不允许用系统 High Contrast 模式反向降低信息层级。

---

## 3. 字体系统

### 3.1 字体栈

```css
--font-ui: -apple-system, BlinkMacSystemFont, "SF Pro Text", "PingFang SC",
           "Hiragino Sans GB", "Helvetica Neue", Arial, sans-serif;
--font-display: -apple-system, BlinkMacSystemFont, "SF Pro Display", "PingFang SC",
                "Hiragino Sans GB", sans-serif;      /* ≥22px 标题 */
--font-mono: ui-monospace, "SF Mono", SFMono-Regular, Menlo, Monaco,
             Consolas, "Liberation Mono", monospace; /* 技术数据 */
```

- `ui-monospace` 在 macOS WebView 中直接映射到 SF Mono，比直接写 `"SF Mono"` 更可靠（后者依赖字体安装）。
- 中文统一由 PingFang SC 承接；不打包第三方字体文件，零加载、与系统观感一致。
- 全局开启 `-webkit-font-smoothing: antialiased; font-kerning: normal;`；**中文不加 letter-spacing**（会破坏字面率），仅拉丁大写小标签使用正字距。
- 字重只用 400 / 500 / 600 / 700；禁用 300（细字在小字号下不可读）、800/900（SF Pro 无对应字重，会被合成）。

### 3.2 字号阶梯（对齐 Apple 人类界面尺度的桌面版）

| 令牌 | Apple text style | 字号 | 字重 | 行高 | 字距 | 用途 |
|---|---|---|---|---|---|---|
| `--t-large-title` | Large Title | 28px | 700 | 1.20 | −0.025em | 仅总览页欢迎标题；工具页一般不用 |
| `--t-title-1` | Title 1 | 22px | 600 | 1.25 | −0.02em | 页面主标题（项目 / 服务器 / 版本管理 / 设置） |
| `--t-title-2` | Title 2 | 20px | 600 | 1.30 | −0.015em | 执行页标题、Sheet 标题用 17px Headline |
| `--t-title-3` | Title 3 | 17px | 600 | 1.35 | −0.01em | 关键区块标题、结果卡标题 |
| `--t-headline` | Headline | 15px | 600 | 1.40 | 0 | 面板标题、字段标签 |
| `--t-body` | Body | **14px** | 400 | 1.45 | 0 | **正文默认**（Apple Body 为 17px，桌面工具为密度下调至 14px，这是唯一刻意偏离） |
| `--t-callout` | Callout | 13px | 500 | 1.45 | 0 | 表格主文、按钮文案、侧栏项 |
| `--t-subhead` | Subheadline | 13px | 400 | 1.40 | 0 | 次要正文、说明 |
| `--t-footnote` | Footnote | 12px | 400 | 1.40 | 0 | 元信息、时间戳、徽标文字 |
| `--t-caption-1` | Caption 1 | 11px | 400 | 1.35 | +0.01em | 表头、分组标签、章节眉标 |
| `--t-caption-2` | Caption 2 | 10px | 500 | 1.30 | +0.02em | **仅限**角标计数、图例计时；不得承载用户必须阅读的信息，必须配 ARIA 标签 |

- 最小实用字号 **11px**（Apple HIG 建议不低于 11pt）；10px 只作装饰性数字角标。v2 中的 9.5px 眉标一律提升到 11px。
- 大号指标数字（总览 4 联）用 28px / 700 / `tabular-nums`，但**不加光晕、不加渐变**，直接落在实色面板上。
- 数字与中文混排时统一 `font-variant-numeric: tabular-nums`，避免状态切换时列宽跳动。

### 3.3 等宽规范（铁律 02）

| 场景 | 字体 | 字号 | 额外 |
|---|---|---|---|
| 日志正文 | `--font-mono` | 12px | 行高 1.6，行号列 32px 右对齐，时间戳列 64px |
| 路径 / 命令 / 版本号 / IP:端口 / 哈希 | `--font-mono` | 11–12px | `tabular-nums`，溢出 ellipsis，禁止折行 |
| 表格数值列 / 耗时 / 速率 / 大小 | `--font-mono` | 12px | 右对齐，`tabular-nums` |
| 状态字形（✓ ✕ ! – ↺） | `--font-mono` | 11px / 700 | 固定 12px 宽槽位，保证后续文字左对齐 |
| 散文、按钮、字段标签、页面标题 | `--font-ui` | ≥13px | 禁止等宽 |

---

## 4. 材质与深度

### 4.1 什么时候用毛玻璃、什么时候用实色

| 区域 | 材质 | 参数 | 理由 |
|---|---|---|---|
| 窗口标题栏 + 工具栏（合并为一条） | **material** | Light `rgba(246,246,248,.72)` + `backdrop-filter: blur(20px) saturate(150%)`；Dark `rgba(30,30,32,.72)` + 同参数；底边 1px `--color-separator`。窗口失活时降为实色 + `label-3` 文字 | 与 macOS 统一标题栏一致，是系统唯一的"招牌通透"位置 |
| 侧栏 | **默认实色** `--color-bg-secondary`；仅当用户显式开启「系统通透」偏好时启用同款 material | 实色为推荐默认值 | 侧栏含守护进程状态点与计数；壁纸透视会污染状态色，且长驻工具需要稳定背景 |
| 表格 / 卡片 / 分组框 / 日志 / 输入 | **实色** | `--color-bg` / `--color-bg-secondary` / `--color-fill-4` | 信息密度场景必须纯净背景；等宽文本对比度不可被模糊影响 |
| Sheet / 对话框 / Popover | **实色 + 阴影** | `--color-bg`，无 backdrop-filter；背景只加 scrim | 浮层靠阴影建立层级，Apple 也不让浮层自身透明 |
| Toast / 「回到最新」浮标 | **实色 + 阴影** | `--color-bg-secondary` + 1px `--color-separator-opaque` | 小浮层不需要材质 |

**禁止**：① 全窗口毛玻璃；② 多个 `backdrop-filter` 嵌套；③ 状态徽标/进度条/日志区使用半透明；④ `saturate()` 过高导致叠在上面的状态色偏色。若 WebView 的 `backdrop-filter` 性能不达标（滚动日志时掉帧），**直接降级为实色标题栏**——视觉损失小于性能损失。

### 4.2 边框与分隔线

- 全应用统一 **1px CSS hairline**（Retina 下为 2 物理像素；若 dpr≥2 且渲染稳定可用 0.5px，但需全局一致，禁止混用）。
- 分隔线颜色一律 `--color-separator`；需要不透明描边（控件外框、浮层边）用 `--color-separator-opaque`。
- 同层级之间优先用**背景明度差 + 分隔线**，不用阴影；表格行之间只用分隔线，最后一行不画线。
- 分组框：浅色下如放在 `--color-bg` 上则加 1px hairline；如放在 `--color-grouped-bg` 上则**无边框**，仅靠背景差。Dark 下同理。
- 输入框与 Segmented 容器用 `--color-separator-opaque` 描边，以确保在实色底上可辨。

### 4.3 阴影（只属于浮层）

```css
--shadow-popover: 0 2px 8px rgba(0,0,0,.10), 0 0 0 1px rgba(0,0,0,.04);
--shadow-sheet:   0 24px 64px rgba(0,0,0,.20), 0 4px 12px rgba(0,0,0,.08);
--shadow-toast:   0 8px 24px rgba(0,0,0,.16), 0 1px 3px rgba(0,0,0,.08);
/* Dark 下第一层 alpha 提高到 .38 / .30 / .26，并保留 1px 边框代替外发光 */
```

- 内容区、卡片、表格、侧栏、标题栏：**零阴影**。
- v2 的窗口外阴影（`0 18px 50px -24px …`）在真实 Tauri 窗口中由系统窗口阴影承担，**原型可保留、产品代码删除**。

### 4.4 圆角尺度（macOS 习惯，比 v2 更紧）

| 对象 | 圆角 | 令牌 |
|---|---|---|
| 窗口 / Sheet | 12px | `--radius-window` |
| 分组框 / 卡片 / 面板 / Popover | 10px | `--radius-group` |
| Segmented 容器 / 徽标 | 6px / 5px | `--radius-control` / `--radius-badge` |
| Button / TextField / 搜索框 / 侧栏项 | 6px | `--radius-control` |
| 表格行 / 分隔线 | 0 | — |
| 进度轨道 / 计数胶囊 / 头像点 | `height / 2`（胶囊） | `--radius-pill` |
| 小图标底（栈标、步骤节点） | 5px | `--radius-small` |

**上限 12px**（仅窗口与浮层）；控件不得超过 6px。这是与 v2「上限 14px、卡片 10px」的明确收紧——Apple 桌面控件的圆角明显小于网页卡片。

---

## 5. 布局与网格

### 5.1 8pt 网格与间距标尺

```css
--sp-1: 4px;   /* 半步，仅图标/字形微调 */
--sp-2: 8px;   /* 基准 */
--sp-3: 12px;
--sp-4: 16px;  /* 同组元素间距 */
--sp-5: 20px;
--sp-6: 24px;  /* 区块间距 */
--sp-7: 32px;
--sp-8: 40px;
--sp-9: 48px;
--sp-10: 64px;
```

- 所有 margin / padding / gap 只能取上表值；**禁止 v2 的 14px、18px、26px、28px 等非网格值**。
- 节奏：组内 8px → 组间 16px → 区块间 24px → 页面边距 24px（≥1280px 宽）或 16px（<1280px）。
- 页面顶部：标题区 24px，标题下 16px 后进入内容；不再使用 v2 的 5px「仪器刻度」装饰线，改为 1px `--color-separator` 或纯留白。

### 5.2 窗口与区域尺寸

| 区域 | 尺寸 | 说明 |
|---|---|---|
| 窗口默认 / 最小 | 1280×800 / 960×600 | 低于最小宽度时侧栏收为图标条 |
| 标题栏 + 工具栏（合并） | **52px** | Traffic Lights 距左 13px，第一控件距灯 20px；居中标题 13px/600；右侧工具 8px gap |
| 侧栏 | **220px**（收起 64px） | 8pt 网格对齐；v2 为 224px，改为 220px |
| 侧栏导航行 | 28px 高，6px 圆角，左右 8px padding | 图标 16px + gap 8px + 13px 文字 + 右侧 11px 等宽计数 |
| 表格表头行 | 28px | `--color-bg-secondary` 底，11px/600，底部 1px hairline |
| 表格数据行 | **36px**（单行）/ **44px**（双行：主文 + 10px 等宽副文） | v2 为 40px+12px padding，Apple 表格更紧 |
| 面板头部 | 40px | 15px/600 标题，右侧 hint 11px mono |
| Sheet | 宽 480px（确认）/ 540px（回滚对照），最大高 80vh | 从标题栏下方滑入，距窗口左右 16px |
| 对话框（轻提示） | 340–420px | 居中，12px 圆角 |
| 抽屉（添加服务器/目标） | 420px | 右侧贴合，12px 左圆角 |
| Toast | 右下 20px 边距，高 36px | 不遮挡状态栏 |

### 5.3 对齐与视觉密度

- 表格：第一列左缩进 16px；文本列左对齐；数值/时间/大小列右对齐 + `tabular-nums`；状态列左对齐（字形需要固定槽位）。`table-layout: fixed` 锁列宽，状态切换不跳动。
- 首列「项目 / 版本 / 服务器名称」允许两行：13px/600 主名 + 11px 等宽路径，总高 44px；不换行到三行。
- 文本测量宽度：说明性 prose 最多 72ch；技术数据列按内容宽度，不强制截断到 prose 宽度。
- 密度折中：**表格 36px 行 + 16px 组距 + 24px 区块距**——比 v2 更紧的行，但比 v2 更规整的组距，这就是「开发者工具的信息密度 + Apple 的呼吸感」。
- 空状态：居中文字 + 11px 等宽补充说明，不放大插图、不放装饰图形。

### 5.4 断点

| 宽度 | 处理 |
|---|---|
| ≥1280px | 完整布局；侧栏 220px；页面边距 24px；总览 4 联指标一行 |
| 1024–1279px | 侧栏 220px；页面边距 16px；总览指标 2×2；回滚对照仍两卡并排 |
| 820–1023px | 侧栏收为 64px 图标条；页面边距 16px；详情双栏变单栏 |
| <820px | 不再支持（桌面应用最小窗口 960px，此档仅理论兜底）：面板堆叠、按钮隐藏文字留图标 + tooltip |

---

## 6. 组件视觉规范

> 每个组件的状态统一约定：`default / hover / active(按下) / disabled / focus`。所有 focus 均为 `:focus-visible` 触发的 **3px accent 环 + 2px 背景色间隔**（`box-shadow: 0 0 0 2px var(--color-bg), 0 0 0 5px var(--color-accent-ring)`），不叠加浏览器默认 outline。禁用态统一 `opacity: .4` + `cursor: not-allowed`，且关键禁用必须配可见文字原因。

### 6.1 Button 按钮

- **形态**：6px 圆角，图标 14px + 6px gap + 文字；`font: 600 13px var(--font-ui)`；不选中文本。
- **尺寸**：sm 28px 高 / padding 0 10px；**default 32px / 0 12px**；large 36px / 0 16px。图标按钮 28×28。
- **变体**：
  - `primary`：填充 `--color-accent`，文字 `--color-accent-ink`，无边框。hover `--color-accent-hover`；active `--color-accent-pressed`（**不用 scale 弹跳**，最多 `translateY(.5px)`）。
  - `secondary`（默认）：底 `--color-bg`，1px `--color-separator-opaque`，文字 `--color-label`。hover 底 `--color-fill-4`；active 底 `--color-fill-3`。
  - `destructive`：底 `--color-danger-soft`，1px `--color-danger-fg`，文字 `--color-danger-fg`，600 字重。hover 底提升到 16% 危险色透明；active 加深边框。
  - `ghost`：透明底无边框，文字 `--color-label-2`；hover 底 `--color-fill-3`，文字 `--color-label`。
- **disabled**：opacity .4，去除 hover/active 变换；危险按钮禁用时文字降为 `--color-label-3` 并保留可见原因（如「有引用，不可删除」）。
- **铁律**：主按钮每屏最多 1 个；危险按钮与普通按钮至少两个维度不同（色 + 边框 + 字重）。

### 6.2 Segmented Control 分段控件

- **形态**：容器 6px 圆角 + 2px padding + 底 `--color-fill-3`；分段 4px 圆角；分段间 1px `--color-separator`。`font: 500 12px`。
- **尺寸**：高 28px（与工具栏按钮同高）；分段 padding 0 10px；执行页四态切换（进行中/成功/失败/回滚）直接用它。
- **状态**：选中段底 `--color-bg` + 文字 `--color-label` + `0 1px 2px rgba(0,0,0,.10)`（Apple 选中段的微投影，是全应用唯一允许控件带阴影的例外）；未选 hover 底 `--color-fill-4`；active 底 `--color-fill-2`；禁用段文字 `--color-label-3`。focus 环包住整个容器。
- **禁止**：段数 > 5；段内放图标+文字混排；用它做「可累积筛选」（那是 Chip 的职责）。

### 6.3 Toolbar 工具栏

- **形态**：与标题栏合并为 52px 一条；52px 内左 Traffic Lights（13px 起点，20px 后接首个元素）、居中窗口/页面标题（13px/600，超长 ellipsis）、右侧工具组（8px gap）。
- **底**：material（见 §4.1），底边 1px `--color-separator`；失活窗口降为 `--color-bg-secondary` 实色 + `label-3` 文字。
- **构件**：搜索框 200×28（6px 圆角，放大镜 14px，`⌘K` 角标 11px mono）；图标按钮 28×28；主题切换与通知各一。
- **状态**：搜索框 hover 边框 `--color-label-4`；focus 时 accent 环；图标按钮 hover 底 `--color-fill-3`；按下底 `--color-fill-2`。
- **禁止**：v2 的 36px 窗栏 + 56px 顶栏双层结构（共 92px，浪费纵向空间）。

### 6.4 Sidebar 侧栏（Source List）

- **形态**：220px 宽，底 `--color-bg-secondary`，右边 1px hairline；分组眉标 11px/600 `--color-label-3` + 0.08em 字距，上边距 16px。
- **行**：28px 高、6px 圆角、左右 8px padding；16px 图标 + 8px gap + 13px/500 文字 + 右侧 11px mono 计数。
- **状态**：
  - default：底透明，文字 `--color-label-2`
  - hover：底 `--color-fill-3`
  - active：底 `--color-fill-2`
  - **selected**：底 `--color-accent-soft`，图标与文字 `--color-accent-text`（Light `#5856D6` / Dark `#A29FFA`），600 字重
  - disabled：`--color-label-3`，opacity .6
  - focus：3px accent 环
- **刻意偏离 Finder**：不用实色 indigo 整行填充 + 白字，因为侧栏底部有守护进程状态点与计数，实色填充会污染状态语义；改用 soft 填充 + accent 文字。也不加 v2 的 3px 左侧色条。
- **底部**：守护进程状态区（8px 绿色实心点 + 11px mono `localhost:7421`），隐私提示 11px `--color-label-3`。

### 6.5 Table / List 表格与列表

- **形态**：整表 10px 圆角容器 + 1px `--color-separator`；表头 28px `--color-bg-secondary` 底；行 36px（双行 44px）；行间 1px hairline，末行无线；**无斑马纹**。
- **状态**：hover 行底 `--color-fill-4`；selected 行底 `--color-accent-soft`（左 2px accent 指示条可选）；键盘 focus 行 inset 2px accent 环；disabled 行 opacity .4 且操作文字给可见原因。
- **操作列**：**常显** ghost 按钮，不依赖 hover 显隐（无障碍与可发现性）；危险操作用 `--color-danger-fg` 文字按钮。
- **铁律落点**：状态列必须「字形 + 文字 + 色」；路径/版本/IP/时间全部等宽右对齐；版本号不允许 ellipsis 到不可读（列宽锁定 ≥120px）。

### 6.6 Card / Grouped Box 分组框

- **形态**：10px 圆角；浅色底 `--color-bg` + 1px hairline，深色底 `--color-bg-secondary` + 1px hairline；头部 40px（15px/600 标题 + 11px mono hint），身体 16px padding，底部可选 1px hairline 页脚。
- **状态**：非交互卡无 hover；可点击卡 hover 底 `--color-fill-4`，active `--color-fill-3`，focus 3px 环；禁用卡 opacity .4。
- **规则**：**只允许一层卡片**，禁止卡中卡。v2 的执行页三阶段卡沿用本规范，但间距从 10px 改为 16px（8pt 网格），圆角从 14px 收到 10px，进度条从 3px 保持 3px 但轨道改 `--color-fill`。
- 分组框内的键值行：11px 标签左 + 13px 等宽值右，行高 28px，行间无分隔线（靠 8px 间距）。

### 6.7 Status Badge 状态徽标

- **形态**：inline-flex，高 20px，padding 0 8px，5px 圆角，`font: 600 11px`，字形与文字间 6px；字形固定 12px 宽槽位（等宽 11px/700）。
- **变体**：`success / warning / danger / info / idle`，分别用对应 `-fg` 文字 + `-soft` 底 + 1px `color-mix(in srgb, <fg> 25%, transparent)` 描边；idle 用 `--color-label-3` + `--color-fill-3`。
- **状态**：default 如上；hover 仅当徽标可点击时底加深一档；active 底再加深；disabled opacity .4；focus 3px 环。
- **铁律**：徽标**永远带文字**，`data-g` 字形只做前缀。当前线上的实心点用 `success-solid` 6px + 3px `success-soft` 光晕（仅此处允许光晕），被替换后降为 `--color-label-4` 且无光晕。

### 6.8 Dialog / Sheet 对话框与表单表单

- **Sheet（回滚确认等重大操作）**：宽 480px（回滚对照 540px），从标题栏下方 12px 处滑入，左右距窗口 16px，12px 圆角，`--color-bg` 实色 + `--shadow-sheet`；scrim `rgba(0,0,0,.35)`（Dark `.55`）。
- **Dialog（轻提示）**：居中 340–420px，12px 圆角，同阴影。
- **结构**：头部 padding 20px，标题 17px/600 + 13px 副文；身体 20px padding、16px gap；页脚 16px 20px、`--color-bg-secondary` 底 + 顶部 hairline，按钮右对齐 8px gap。
- **按钮顺序**：右起为「取消」（accent 填充，默认焦点）/「确认」（destructive 样式）。Enter 触发取消，Esc 关闭，焦点锁定在框内。
- **状态**：出现 250ms ease-out 下滑；关闭 180ms ease-in；hover 按钮按 §6.1；disabled 确认按钮在「目标版本 = 当前线上」时置灰并显示原因文字。
- **禁止**：浮层自身毛玻璃；多层嵌套对话框；把版本号写进 tooltip。

### 6.9 Input / TextField 输入框

- **形态**：32px 高、6px 圆角、1px `--color-separator-opaque`、`--font-ui` 13px（路径/地址/host 字段用 `--font-mono` 12px）、padding 0 8px。占位符 `--color-label-3`。
- **变体**：普通输入、搜索框（28px 高、放大镜 14px、清除按钮 14px）、数值步进（等宽右对齐 + 28px 步进器）。
- **状态**：hover 边框 `--color-label-4`；focus 边框 `--color-accent` + 3px accent 环；active（输入中）保持 focus 环；disabled 底 `--color-bg-secondary`、文字 `--color-label-3`；error 边框 `--color-danger-fg` + 下方 12px 原因文字 + 危险色焦点环。
- **禁止**：输入框内阴影（inset shadow）；用红色边框表达"必填"而错误文案缺失。

### 6.10 Switch 开关

- **形态**：38×22px 轨道（11px 胶囊圆角），Thumb 18px 白色圆 + `0 1px 2px rgba(0,0,0,.2)`，行程 16px。
- **状态**：off 轨道 `--color-fill`（系统灰）；on 轨道 `#34C759`（Light）/ `#30D158`（Dark，**systemGreen，唯一例外于 accent**）；hover 轨道加深一档；active thumb 横向压缩 1px；disabled opacity .4；focus 3px 环包住轨道。
- **语义**：`role="switch"` + `aria-checked`；标签文字 13px/500 左置，11px 等宽副文在下。
- **说明**：此处绿色是 Apple 控件的标准开启态，不违反「状态是主语」——它体积固定、位置局部、不出现在状态表格中。

### 6.11 Progress / Timeline 进度与时间线

- **确定进度**：轨道 4px 胶囊（`--color-fill`），填充 `--color-accent`；三阶段卡内轨道 3px；完成的段用 `--color-success-solid`。数值变化 250ms linear 过渡。
- **不确定进度**：4px 胶囊 indeterminate（accent 色块 1.2s ease-in-out 往复），**替代** v2 的静态脉冲圆点；NowBar 左侧用 16px Apple 式旋转环（800ms linear），静态 `●` 只保留在图例中。
- **步骤列表（8 步）**：两列网格，8px 行距；节点 20px，完成 = 绿色 `✓` 圆，失败 = 红色 `✕` 圆，跳过 = 灰色虚线 `–`，进行中 = accent 旋转环；节点间连接线 1px `--color-separator`，完成段转 success。默认折叠，展开不挤压日志区。
- **状态**：节点 hover（可点步骤）底 `--color-fill-3`；active `--color-fill-2`；disabled `--color-label-4`；focus 3px 环。
- **时间线（总览动态）**：节点 22px 圆 + 字形 + 淡底；右端 11px 等宽时间；行间 1px hairline；不加发光。

---

## 7. 图标与状态字形

### 7.1 SF Symbols 思维方式

- **语义命名，不用外观命名**：图标 id 用 `checkmark.circle.fill`、`xmark.circle.fill`、`exclamationmark.triangle.fill`、`arrow.counterclockwise.circle.fill`、`server.rack`、`externaldrive`、`gearshape`、`magnifyingglass`、`plus`、`ellipsis.circle`、`sidebar.left`、`terminal`。禁止 `icon-red-x` 这种把颜色/语义焊死的名字。
- **weight 一致**：同一表面只用一种 weight——导航/表格用 `.regular`（16px），按钮/工具栏用 `.medium`（14–16px），状态徽标用 `.bold`（11px）。一行内不混 weight。
- **统一描边几何**：WebView 内用内联 SVG sprite 模拟 SF Symbols——`stroke-width: 1.7`（16px 时）、`stroke-linecap: round`、`stroke-linejoin: round`、`fill: none`、`color: currentColor`；这样自动继承主题文字色与 accessibility 对比度。
- **光学对齐**：16px 图标在 28px 行内垂直居中；图标与文字间距固定 8px（按钮内 6px）；不用 `translateY` 逐个别扭微调。

### 7.2 LDP 状态字形映射与决策

| 原字形 | 含义 | 对应 SF Symbol | 决策 | 说明 |
|---|---|---|---|---|
| `✓` | 成功 / 完成 / 通过 | `checkmark.circle.fill` | **保留** | 语义清晰，SF Mono 与苹方渲染稳定 |
| `✕` | 失败 / 错误 | `xmark.circle.fill` | **保留** | 与 ✓ 形状对偶，远距离可辨 |
| `!` | 注意 / 待处理 / 生产 | `exclamationmark.triangle.fill` | **保留** | 三角警示是 Apple 标准语义；仅字形外框可换 SVG |
| `–` | 未开始 / 跳过 / 无数据 | `minus.circle` / `circle.dashed` | **保留** | 用 `--color-idle-fg`，虚线节点时用 dashed |
| `↺` | 回滚 / 历史动作 | `arrow.counterclockwise.circle.fill` | **保留但换渲染** | `↺` 在部分字体里偏小偏细；关键处（时间线/对照卡）用 SVG 箭头替代，徽标内可继续用字符 |
| `●` | 进行中 | `progress indicator` | **替换为动态旋转环** | 静态圆点只作图例；进行中一律用 16px spinner（尊重 Reduce Motion 时降级为静态 `●`） |
| （新）`ⓘ` | 中性提示 | `info.circle.fill` | **新增** | 与 `--color-info-fg`（teal）配对，避免把 info 提示写成 warning |

**统一规则**：字形永远在前、等宽、固定 12px 槽位、字重 700、颜色取状态 `-fg`；永不旋转（spinner 除外）、永不缩放、永不单独出现（必带文字或 ARIA label）。

### 7.3 WebView 落地约定

- SF Symbols 是原生字体符号，Tauri WebView 无法直接调用；**不要**尝试用 `font-family: "SF Symbols"`。用 SVG sprite 按语义 id 组织，名称与 SF Symbol 对齐，未来若接原生层可一一替换。
- 所有图标 `aria-hidden="true"`，语义由相邻文字或 `aria-label` 承担；状态图形必须有文字冗余（铁律 01）。

---

## 8. 动效

| 场景 | 时长 | 缓动 | 位移 |
|---|---|---|---|
| hover / focus 反馈 | 100ms | `ease-out` | 无位移，仅底色/边框 |
| 按钮按下 | 80ms | `ease-in` | ≤0.5px |
| 状态徽标/步骤切换 | 150ms | `cubic-bezier(.2,.8,.2,1)` | 仅颜色交叉淡入，不缩放 |
| 行插入 / 移除 | 150ms | ease-out | 4px 上移淡入；列表 stagger ≤3 行 × 20ms |
| Segmented / Disclosure 展开 | 200ms | `cubic-bezier(.2,.8,.2,1)` | 高度/旋转 90°，无弹跳 |
| Sheet 进场 / 出场 | 250ms / 180ms | ease-out / ease-in | translateY(−12px) → 0 |
| 抽屉进场 / 出场 | 260ms / 200ms | ease-out / ease-in | translateX(100%) → 0 |
| 进度条数值变化 | 250ms | `linear` | 仅宽度 |
| indeterminate 往复 | 1200ms | `ease-in-out` 循环 | 色块平移 |
| Spinner 旋转 | 800ms | `linear` 循环 | 旋转 |

```css
--ease-out: cubic-bezier(.16,1,.3,1);
--ease-in-out: cubic-bezier(.4,0,.2,1);
--ease-in: cubic-bezier(.4,0,1,1);
```

**约束**：只允许上表三种缓动 + `linear`；禁止 `cubic-bezier` 带回弹/overshoot；禁止 `scale()` 超过 0.98；同一屏同时进行的循环动画不超过 2 个（spinner + indeterminate），避免" Ansicht 很忙"。

**Reduce Motion**：`@media (prefers-reduced-motion: reduce)` 下所有 duration 归零（0.01ms），spinner 降级为静态 `●`，indeterminate 降级为静态 50% 轨道填充，Sheet/抽屉直接出现，日志自动滚动关闭平滑而改瞬时跳到最新。状态变化仍通过**字形 + 文字**传达，不依赖动画。

---

## 9. 与 v2 暖纸方案的差异对照

| 维度 | v2 暖纸方案 | Apple v1 | 决策 | 原因 |
|---|---|---|---|---|
| 产品定位 | Instrument Workbench（自创仪表语言） | macOS 原生开发者工具 | 替换 | 用户明确要求 Apple HIG；从"网页作品"回到"系统工具" |
| 应用底色 | `#F3F2EC` 暖纸 / `#15181B` 暖炭 | `#FFFFFF` / `#000000`（系统背景） | 替换 | Apple 冷中性灰；与系统应用同屏无色温割裂 |
| 品牌色 | 深钴蓝 `#2E4C8F` / `#9BB5F5` | systemIndigo `#5856D6` / `#5E5CE6` | 替换 | 保留蓝紫血统但纳入系统语义；新增 `--accent-text` 修 Dark 对比度 |
| 中性文字 | 暖 ink `#1B201C/#57605A/#8B938C` | `label` 系列 `#000/#6E6E73/#AEAEB2` | 替换 | 对齐系统语义层级与对比度 |
| 状态色 | 自定义 ok/warn/bad/info | systemGreen / Orange / Red / Teal | 替换（语义映射） | 与系统认知一致；拆 solid/fg/soft 三层解决对比度 |
| 状态字形 | ✓ ✕ ! – ↺ ● | 全部保留；`●` → spinner，`↺` 关键处用 SF 语义 SVG | 部分保留 | LDP 铁律 + Apple「状态不只靠颜色」；字形是资产不是装饰 |
| 仪器刻度线 `repeating-linear-gradient` | 品牌指纹，每页标题下 | **移除**，换 1px hairline / 纯留白 | 替换 | Deference 原则：装饰与状态争夺注意力 |
| 顶部栏 | 36px 窗栏 + 56px 顶栏 = 92px | 合并 52px 工具栏 | 替换 | macOS 标题栏-工具栏一体，给日志让出 40px |
| 侧栏 | 224px + 3px 左侧选中色条 | 220px + soft 选中填充 + accent 文字，无色条 | 部分替换 | Apple source list 惯例；避免实色填充污染状态点 |
| 圆角 | 4/7/10/14px，上限 14 | 5/6/10/12px，控件 ≤6、窗口 12 | 替换 | macOS 控件圆角更紧 |
| 间距 | 4/8/12/14/16/20/24/26/28… | 严格 8pt（4 为半步），禁 14/18/26/28 | 调整 | Apple 8pt 网格，节奏可预测 |
| 毛玻璃 | 明确禁用 | 仅标题栏启用；侧栏默认实色、可偏好开启 | 部分替换 | Apple material 有明确层级语义；内容区仍实色 |
| 阴影 | 仅浮层，单大阴影 | 仅浮层，双层参数；窗口外阴影交给系统 | 保留 + 精化 | 层级靠阴影但不过度 |
| 表格行 | 40px + 12px cell padding | 36px 单行 / 44px 双行，无斑马纹 | 替换 | Apple 表格更紧、更安静 |
| 字号 | 9.5–31px 混合刻度 | 10–28px 对齐 Apple text styles；最小实用 11px | 替换 | 消除 9.5px；正文 14px 是密度妥协 |
| 按钮 | 34px / 28px | 32px / 28px（大 36） | 替换 | Apple 控件尺度 |
| 危险按钮 | 红字 + 淡红底 + 700 | danger 描边 + 淡底 + 600，默认焦点取消 | 保留铁律，形态 Apple 化 | 与 Apple「最不破坏默认」一致 |
| 回滚对照卡 | 品牌色边 + 品牌浅底 | accent-soft 边 + 底（Indigo），两卡等宽、版本号不省略 | 保留结构，换色 | 铁律「回滚必须带版本号与目标」不变 |
| 磁盘水位环 | 52px `conic-gradient` 圆环 | 4px 线性水位条 + 28px 等宽数字 | 替换 | 避免 iOS 健康 App 既视感，降低装饰权重 |
| 动效 | rise 340ms + 统一 160ms | 100–260ms 分级，ease-out/in，无弹跳 | 替换 | Apple 克制；Reduce Motion 保留 |
| 信息架构 | 总览默认首页；项目/服务器/版本/设置四栏 | **完全保留** | 保留 | 用户熟悉，且 v2 判断正确 |
| 三条铁律 | 状态主语 / 技术数据等宽 / 危险可辨 | **完全保留** | 保留 | LDP 产品根基，不因换皮让步 |

---

## 10. 交给下游的不可协商项（视觉侧）

1. 令牌必须走 CSS 变量，双主题只切 `:root` / `[data-theme="dark"]`；代码中禁止硬编码色值。
2. 顶部栏必须合并为 52px；侧栏 220px；表格行 36/44px；控件圆角 ≤6px、窗口/浮层 12px。
3. 状态色三层令牌（`-solid` / `-fg` / `-soft`）不得互相顶替；文字一律用 `-fg`，禁止直接用 system 原色写正文。
4. 所有技术数据 `--font-mono` + `tabular-nums`；散文与按钮文案 `--font-ui`；10px 只作角标。
5. 浮层实色 + 阴影，内容区零阴影；全应用最多标题栏一处 material，性能不达标即降级实色。
6. 危险操作：描边 + 淡底 + 600 字重 + 可见原因文字；确认 Sheet 默认焦点「取消」，Enter 触发取消，版本号与目标不得省略。
7. 所有动效 100–260ms 三缓动 + linear；`prefers-reduced-motion` 必须生效；状态三重编码（色 + 字形 + 文字）不得删减。
