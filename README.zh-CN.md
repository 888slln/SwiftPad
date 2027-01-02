# SwiftPad（简体中文汉化版）

> 基于 [888slln/SwiftPad](https://github.com/888slln/SwiftPad) 0.13.0 的简体中文分支。
> 一款用 Rust 编写的 Windows 快速文本/代码编辑器，Notepad++ 的轻量替代品。

SwiftPad 启动约 30 毫秒，不到半秒即可打开 1 GiB 的大文件，兼容许多 Notepad++ 插件；无需账号、无遥测、无需管理员权限。

## 本分支做了什么

- **界面全面汉化**：菜单栏、右键菜单、查找/替换/在文件中查找弹窗、快捷键映射器、设置、工具、插件管理、更新提示、安装/卸载程序、状态栏、错误与提示信息、JSON/XML 整理报错、正则表达式报错、文件类型筛选描述等约 950 条界面字符串已翻译为简体中文。
- **新版功能同步翻译**：0.13.0 新增的快捷键映射器（命令分组、光标动作描述、冲突提示）、标签重命名、文件链接检测、右键「使用 SwiftPad 编辑」等界面一并汉化。
- **中文字体适配**：界面字体优先使用 `Microsoft YaHei UI`（不存在时回退到 `Segoe UI`），中文渲染更清晰，菜单和状态栏按中文重新排版。
- **语言名与单复数处理**：语言菜单里的 `Plain text` / `Batch` / `Diff` 显示为「纯文本 / 批处理 / 差异」；新建标签页显示为「新建 1」「新建 2」；提示语（如「已从 Notepad++ 打开 3 个标签页」）按中文习惯拼接，不再出现英文复数 `s`。
- **可复现的翻译流程**：所有译文以「英文原文 → 中文」对照表的形式放在 [`tools/zh/maps/`](tools/zh/maps)，由 [`tools/zh/apply.py`](tools/zh/apply.py) 应用到 `src/*.rs`，方便后续同步上游或修正译法。

## 未汉化的部分

- `docs/` 下的英文文档（`guide.md`、`shortcuts.md`、`benchmarks.md` 等）仍为英文，尚未翻译。
- 插件自身提供的菜单和界面由各插件决定，取决于插件作者是否提供中文。
- 快捷键名称（如 `Ctrl+F`、`Backspace`、`Insert`）按中文软件惯例保留英文。
- 主题名称（如 `Monokai`、`Dracula`）保留原名。

## 构建

需要 [Rust](https://rustup.rs) 与 PowerShell 7。此处沿用上游的 GNU 工具链方式（`rustup toolchain install 1.98.1-x86_64-pc-windows-gnu`，并准备 [w64devkit](https://github.com/skeeto/w64devkit) 2.12.1 解压到 `target/w64devkit`），或使用装有 Visual Studio C++ 生成工具的默认 MSVC 工具链：

```powershell
.\build.ps1
```

只构建离线版（不含更新程序）：

```powershell
cargo build --release --features offline
```

产物位于 `dist/SwiftPad` 与 `dist/SwiftPad-Offline`，以及对应的 ZIP 和安装程序。

修改译文后重新应用：

```powershell
python tools/zh/apply.py
```

## 与上游同步

本分支的改动集中在 `src/*.rs` 的界面字符串、少量与之配套的逻辑（`plural()` 中文支持、语言名匹配、界面字体）以及 `tools/zh/`。同步上游时，先合并上游提交，再按需修正 `tools/zh/maps/*.tsv` 中新增或变动的字符串，重新运行 `apply.py` 即可。

## 许可证

MIT License。包含 Neil Hodgson 的 Scintilla 与 Lexilla（遵循其各自许可证，见 `vendor/Scintilla-License.txt`）。SwiftPad 是独立项目，与 Notepad++ 无关。

原版项目与下载：<https://github.com/888slln/SwiftPad>
