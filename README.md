# MHGU Charge Blade to 4G

2026-11-10已按用户要求把原分析说明移入Obsidian统一归档。

- [现行知识库总览](<D:/Work/obisidian-note/逆向/MHGU/docs/overview.md>)
- [本专题](<D:/Work/obisidian-note/逆向/MHGU/docs/modules/methodology.md>)
- [原文 S0352](<D:/Work/obisidian-note/逆向/MHGU/backup/2026-11-10/projects/MHGU-Charge-Blade-to-4G/README.md>)

原文SHA256为 `6fd6653b7f916a24110a8546a8ad7254133e2dff2dec13def9a5b0f7251cc5d2`，版本和验证范围以归档原文及现行专题说明为准。

## 工程使用段

以下保留当前工程原README的安装、配置和构建段，便于原有入口及打包使用。详细分析在上方统一归档中。

## 安装与使用

1. 安装配套 Forge 前置。
2. 将盾斧 NRO 放入 MHGU Mod 的 `romfs/nativeNX/plugins/`。
3. 完全退出并重启游戏。按 `+` 翻到最后一页，选择「盾斧表现力变4G」或「盾斧派生变4G」。首次运行时会在用户存档生成 INI。

```text
romfs/nativeNX/plugins/cb_presentation_to_4g.nro
romfs/nativeNX/plugins/cb_moveset_to_4g.nro
```

使用发布 NRO 时，无需额外复制项目里的参考资源。

旧的 `cb_style_to_4g.nro`、`cb_saed_to_4g.nro`、`cb_hitdata_to_4g.nro`、`cb_overpowered.nro` 已整合进 Moveset，不要重复安装。部署脚本会备份并停用旧Style NRO。同一功能的旧插件或金手指也不要同时启用。

覆盖同名 NRO 后重启即可更新，已有配置保留。移出对应 NRO 并重启即可停用该插件。

## 崛起动作

装备盾斧并启用「追加崛起狩技」后，可在道具箱装备变形前进、完全充能反击、击斧跳跃、空中冲刺和随机应变之架势。反击特化斧变剑默认关闭。启用时在 `main+0x011D7F70` 接管原版入口，执行反击特化动画、GP、攻击和派生。新增动画、狩技记录和名称都在 `cb_moveset_to_4g.nro` 内。

新狩技名称和说明使用简体中文，五招所需能量均与绝对回避一致，普通计量为 250。剑、盾的独立动画及逐帧握持数据也内嵌在 NRO 中。

击斧跳跃和空中冲刺在起手时锁定朝向，只有接招时可按摇杆选方向。`X` 接 GU 空中斧下劈 `0x17`，防御键接空中斧变剑 `0x31`（空战为 `0x5A`）。击斧跳跃 `A` 接空中大解 `0x51`，红盾 `X+A` 接空中超解 `0x52`。空中冲刺 `A` 接瓶爆。

变形前进、完全充能反击、随机应变的七种新后继使用独立 ID `0xB5–0xBB`，复用 GU 原生一解、二解、变形与解放前置函数。[现行后继映射](<D:/Work/obisidian-note/逆向/MHGU/docs/modules/moveset.md>)

人物、剑、盾的新增 LMT 在游戏加载盾斧动画库完成后一次注册到空槽；动作播放时只查槽号。`0xB5–0xBB` 使用新增 variant 读取独立动画记录，保留 GU 原记录的命中与派生数据。

[完整 Moveset 审计](<D:/Work/obisidian-note/逆向/MHGU/docs/2026-12-05_审查-Moveset完整动作与Hook-report.md>)列出了全部 LMT、18个新动作号、69个可能 Hook 的条件与修改，以及现存实现缺口。

## 修改配置

从 `+` 菜单最后一页按 `A` 打开「盾斧表现力变4G」或「盾斧派生变4G」。表现力有四页，派生有三页。上下选择配置项，左右翻页。按 `A` 编辑当前项，左右选值，再按 `A` 保存，或按 `B` 取消。左下角显示当前配置项或候选值的中英说明。

两套配置由各自的盾斧 NRO 提供。若同时安装 Native Mod Menu，其页面排在盾斧入口之前。

- 派生、HDP、盾补正、收斧时长和反击特化按风格设置。追加崛起狩技、大姐瓶爆震屏、超解变 4G 及其资源档位由全风格共用。
- 按风格设置的改动默认仅在 4G 启用。J 防加大解前置及反击特化斧变剑默认关闭。

按 `A` 确认后写入当前用户存档，重启游戏后生效。使用现有的 `savedata:/cb_presentation_to_4g.ini` 和 `savedata:/cb_moveset_to_4g.ini`。旧的 `[plugin] enabled` 仍可在 INI 中手工设置。

| 配置区域 | 可以调整的内容 |
| --- | --- |
| Presentation | 音效、盾牌特效及独立的 4G 大解命中／超解砸地特效。分别选择音效或特效任务，再调开关和帧数 |
| Moveset | 用「编辑风格」选择要配置的风格，独立修改派生、命中数据、数值、动画和收斧时长 |
| SAED | 超解改动总开关、瓶爆特效档位；时序与轨迹随总开关启停 |

默认配置模板放在 `conf/`。[Presentation](conf/cb_presentation_to_4g.ini) · [Moveset](conf/cb_moveset_to_4g.ini)

装备箱选择 4G 后随原版存档保存。登记装备套装时会记录当前风格，应用套装会随装备恢复。旧 INI 中的 `[style] selected` 没有角色或套装对应关系，升级后在装备箱重新选一次 4G，再登记需要的套装。

## 编译

本仓库可以单独编译，不需要本机的 MHGU-forge 工作区。构建时从公开仓库获取固定提交的 Forge SDK 和对应打包工具；工具安装在项目的 `target/` 内。

准备以下环境：

- Git、Rust nightly 和 `rust-src`。
- devkitPro / devkitARM。
- Windows 使用 devkitPro 的 MSYS2 Bash；Rust MSVC 工具链需要本机 C++ Build Tools。默认 devkitPro 安装位置为 `C:/devkitPro`，其它位置通过 `DEVKITPRO` 指定。

从本仓库根目录编译：

```bash
rustup toolchain install nightly --component rust-src
bash "build.sh"
```

Windows 也可以在仓库根目录使用 PowerShell；以下选项只影响当前进程的脚本执行：

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\build.ps1
```

首次构建需要联网下载依赖。依赖已缓存后可执行 `bash "build.sh" --offline`，PowerShell 在同一命令末尾加 `-Offline`。

最终文件统一放在：

```text
dist/
  cb_presentation_to_4g.nro
  cb_moveset_to_4g.nro
```

构建输出统一在 `dist/`；编译缓存与工具在 `target/` 中，`dist/` 和 `target/` 都不提交到 Git。构建不需要游戏本体文件。

可手动安装 `dist/` 中的文件，也可指定插件目录：

```bash
bash "deploy.sh" "/path/to/mod/romfs/nativeNX/plugins"
```

脚本复制两个 NRO。默认 INI 由插件在用户存档生成。
