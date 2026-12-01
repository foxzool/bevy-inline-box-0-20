# bevy-inline-box-0-20

Bevy 0.20.1 `InlineBox` / `InlineImage` 的可运行实验仓。对照 wiki 研究笔记 §6 的 12 项，在本机留下 tee 日志。

本仓库不写文章，不改 wiki，也不代替一次有 GPU 的复跑。下面的「结果」只写这次虚拟机日志里实际出现的观测。

## 范围

- 版本：crates.io 上的 Bevy **0.20.1**。`Cargo.toml` 写死 `bevy = "=0.20.1"`，并提交 `Cargo.lock`。没有 git 依赖，没有 0.21。
- `cargo tree -i bevy`：`bevy v0.20.1`。
- `cargo tree -i parley`：锁文件解析到 **`parley v0.11.1`**（`bevy_text 0.20.1` 的依赖声明是 `parley = "0.11.0"`，caret 允许 0.11.x）。这不是 parley 0.13。不要把 0.13 的对齐改动写成 0.20.1 的行为。
- 官方例子 `examples/inline_image.rs` 与 tag **v0.20.1** 的文件字节相同，git blob `71b82d44a759c7893665c549dcca46eab35b6bb6`（1647 字节）。例子本身没有加提前退出。
- 官方素材取自 tag v0.20.1，不是 `latest`：
  - `assets/branding/bevy_logo_dark.png`，git blob `3e2cbdf5198291c88253b210066e67aefe21bca6`，sha256 `9395b8b86dfda80feec6782521816d550235232cfdc2b771e956e14a20038ad7`，IHDR 520×130
  - `assets/branding/bevy_bird_dark.png`，git blob `ed81a69903d7ecae24bbdffed3e1ec703d029389`，sha256 `7b90571125870b8ca14002ce544a6b8ab7aef1c03a20d327e2e56b9e15d73ed0`，IHDR 256×256
- 例子用 `asset_server.load("branding/...")`。Bevy 默认资源根是工作目录下的 `assets/`，所以文件放在 `assets/branding/`。`cargo run` 的工作目录必须是 crate 根。
- 其余图片都在程序里用 `Assets<Image>` 生成，日志标了 `OBS synthetic_image`。0 尺寸的图只放在 `MAIN_WORLD`，避免把 0 尺寸纹理交给 wgpu。
- 不做 `Val::Em` / `Rem`、字体回退、`PanOrbitCamera`。
- `logs/` 和 `target/` 不入库。

## 目录

| 路径 | 内容 |
|---|---|
| `examples/inline_image.rs` | v0.20.1 官方例子，字节与 tag 一致 |
| `examples/probe/` | §6 第 2–11 项的探针。`--frames` 或环境变量 `INLINE_FRAMES` 控制跑多少帧后退出，stdout 打 `OBS` 行 |
| `assets/branding/` | v0.20.1 的两张官方 PNG |
| `run-step.sh` | 把命令、Asia/Shanghai 时间、rustc/cargo 版本、退出码 tee 到 `logs/<名字>.log` |
| `run-experiments.sh` | 按顺序跑下面的 01–23 |
| `citation-lock.sh` | 第 12 项：本地 blob 与 bevy.org / GitHub API 对照 |

`run-step.sh` 在未设置 `RUSTUP_TOOLCHAIN` 且本机有 1.99.0 时选用它，不改 rustup 默认工具链。Bevy 0.20.1 的 `rust-version` 是 1.97.1。它不设置 `VK_DRIVER_FILES`，也不把 `LIBGL_ALWAYS_SOFTWARE` 设成 1。有硬件 GPU 的机器直接 `bash run-experiments.sh`。要复现这次 lavapipe 日志，加 `INLINE_SOFTWARE=1`（脚本才会指向 `lvp_icd.json`）。

下面 §6 表里的日志是改这几处之前打的：那些日志头里的 `VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json` 和 `LIBGL_ALWAYS_SOFTWARE=1` 来自当时的包装脚本。像素结论仍然只描述那些文件。

探针默认关掉 `PipelinedRenderingPlugin`（`--no-pipeline`）。这次机器上的对照见 `logs/smoke-item5.log`（默认管线，截图像素全 0）和 `logs/smoke-nopipe.log`（关掉之后出现白色字形）。官方例子进程不加这个开关。第 06 步设置 `WINIT_UNIX_BACKEND=x11`，因为 `xwininfo` 看不到原生 Wayland 窗口。`--no-render` 会直接以退出码 1 拒绝：那个插件组合缺 `Assets<Mesh>`，会在布局系统里 panic。截图没写成、或 25 秒内没读回时，探针以非 0 退出。`run-experiments.sh` 会跑完所有步骤；任一步非 0，脚本最后退出 1。

## 复现

这次日志的环境：rustc **1.99.0**（b940084d7 2026-09-28），cargo 1.99.0，`DISPLAY=:1`，没有 `/dev/dri`，Vulkan 软件适配器 `llvmpipe (LLVM 20.1.2, 256 bits)` / Mesa 25.2.8。有 GPU 的机器（例如 zool-gtr，rustc 1.99.0，`/dev/dri` 存在）用下面的命令重跑，不要设 `INLINE_SOFTWARE`，也不要沿用本页的像素结论。

Linux 上 Bevy 默认 features 会编 wayland，即使窗口走 X11 也需要：

```bash
sudo apt-get install -y pkg-config libwayland-dev libxkbcommon-dev libxkbcommon-x11-dev \
  libx11-dev libxcursor-dev libxrandr-dev libxi-dev libxfixes-dev libxinerama-dev \
  libudev-dev libasound2-dev mesa-vulkan-drivers
```

```bash
git clone https://github.com/foxzool/bevy-inline-box-0-20
cd bevy-inline-box-0-20
rustup toolchain install 1.99.0 --profile minimal
bash run-experiments.sh
```

`run-experiments.sh` 里某一步非 0 也不会停掉后面的步骤。只跑一项时：

```bash
bash run-step.sh 02-cargo-tree-parley . cargo tree -i parley
bash run-step.sh 05-item1-official-metrics . \
  cargo run --example probe -- --no-pipeline --item 1 --frames 18 --case default
bash run-step.sh 06-item1-official-example . bash -c 'cargo run --example inline_image'
```

窗口类探针把 PNG 写到 `logs/itemNN-<case>.png`（不入库，不上传）。官方例子另外用 `xwd` 抓根窗口到 `logs/item01-official-root.xwd`。

## 结果

日志头都是 `2026-11-30`，时区 `CST +0800`。判定只来自这些文件。`direct_resolve` 行是调用 `InlineImage::resolve_inline_box_size` 的函数结果，和系统写进 `InlineBox` 的结果分开。

| # | 日志 | 状态 | 这次日志里的结果 |
|---|---|---|---|
| 1 | `05-item1-official-metrics.log`，`06-item1-official-example.log` | ran | 未改过的 `cargo run --example inline_image` 打开了标题 `inline_image` 的窗口（xwininfo：1267×713），根窗口 xwd 里有一块约 x=84..864、y=366..460 的 maroon（BGRX `00 00 80 00`，rgb(128,0,0)），与例子的 `BackgroundColor(MAROON)` 一致。探针里 logo `height=30` 的 `InlineBox` 为 InFlow `[120, 30]`，bird `width=30` 为 InFlow `[30, 30]`，与 `resolve_inline_box_size` 一致。截图中心：logo `(236,0,0)`，bird `(236,236,0)`。 |
| 2 | `07-item2-load.log`，`08-item2-transparent-mutated.log` | ran | 第 1 帧未加载的 logo、延迟句柄、失败句柄都是 OutOfFlow、size `[0, 0]`，布局矩形边长 0。logo 在第 5 帧变为 InFlow `[120, 30]`，该行 `layout_size` 从 185×34 变为 305×34。延迟图在第 6 帧插入，第 7 帧变为 InFlow `[40, 20]`，`layout_size` 185×34 → 225×34，截图中心是品红 `(255,0,255)`。失败句柄到第 24 帧仍是 OutOfFlow 零尺寸，中心是清屏色。默认 `TRANSPARENT_IMAGE_HANDLE`（改像素前 data=`[255,255,255,0]`，1×1）从第 1 帧起就是 InFlow `[1, 1]`；设了 50×20 则是 InFlow `[50, 20]`，两处采样都是清屏色。把同一句柄的像素改成不透明品红并设 80×40 后，框是 InFlow `[80, 40]`，截图 `magenta=0`，中心仍是清屏色 `(13,13,20)`。 |
| 3 | `09-item3-sizes-and-zero.log`，`10-item3-both-screenshot.log` | ran | 8×4 图同时设 40 和 40：InFlow `[40, 40]`，截图被青色 `(0,200,255)` 铺满，宽高比没有保留。只设 width=40：InFlow `[40, 20]`。单边用到 0 尺寸时，函数结果是 `inf` 或一个分量为 0；系统写入 OutOfFlow、size `[0, 0]`，进程没有在除法处退出。0×0 图同时设 40 和 15：InFlow `[40, 15]`。这张 0 尺寸图没有送进渲染世界，其采样是清屏色。 |
| 4 | `11-item4-tint-flip.log` | ran | 32×16 图案（绿西北、红左半、蓝右半、白东南）显示成 64×32，五条都是 InFlow `[64, 32]`。角点：不翻转西北 `(20,220,20)`、东南 `(240,240,240)`；黄色着色西北 `(20,220,0)`、东南 `(240,240,0)`；`flip_x` 西北 `(20,20,220)`、东南 `(220,20,20)`；`flip_y` 西北 `(220,20,20)`、东南 `(20,20,220)`；两个都翻时西北 `(240,240,240)`、东南 `(20,220,20)`。 |
| 5 | `12-item5-default-vs-inflow.log` | ran | `InlineBox::default()` 为 OutOfFlow、size `[0, 0]`，布局矩形边长 0，后面字形的 x 是 67.6。显式 InFlow 80×30 的矩形是 `(57.6, 0)`–`(137.6, 30)`，后面字形的 x 是 147.6。截图 `white=1842`。 |
| 6 | `13-item6-text2d-box-sprite.log`，`14-item6-text2d-box-no-sprite.log` | ran | 两种情况下 `TextLayoutInfo::inline_boxes` 都有这一项：InFlow，矩形 `(38.4, 6)`–`(88.4, 30)`，`rect_size=[50, 24]`，`scale_factor=1`，`layout_size=[127, 39]`。有 Sprite 时截图 `white=588`。不生成 Sprite 时（`sprite=false`）布局从第 2 帧起同样有这一项，截图 `white=0`。 |
| 7 | `15-item7-text2d-image.log` | ran | Text2d 树下的 `InlineImage`（不透明品红 48×48，场景里没有 UI `InlineImage`）把 `InlineBox` 更新成 InFlow `[48, 48]`，布局矩形 48×48。截图 `magenta=0`、`white=637`：这次画面上没有画出这张图。 |
| 8 | `16`–`19` 的 `item8-*.log` | ran | 矩形已经乘过布局的 `scale_factor`，原点在文本块内。`content_box.min + rect.center` 在四次截图里都打到青色图 `(0,255,255)`。scale 1：`scale_factor=1`，矩形 40×20，窗口物理 1000×700。窗口 scale 2：`scale_factor=2`，矩形 80×40，测到的物理尺寸是 1920×1143（`override=Some(2.0)`）。只开 `UiScale=2`：窗口 scale 仍是 1，`scale_factor=2`，矩形 80×40，`inverse_scale=0.5`。两者都是 2：`scale_factor=4`，矩形 160×80。旁边的空 `InlineBox` 采样是清屏色。 |
| 9 | `20-item9-schedule.log` | ran | 第 5 帧在 Update 把 `width/height` 设为 80/24 时，`InlineBox` 仍是 `[10, 10]`，`inline_boxes` 仍是 10×10 的旧矩形。`update_inline_image_boxes` 之后框变成 `[80, 24]`，矩形还是旧的。`text_system` 之后 `layout_size` 从 162×34 变为 232×34，矩形变为 80×24。第 6 帧的 First 读到的已经是新矩形。 |
| 10 | `21-item10-textspan-child.log` | ran | UI 和 Text2d 的 reader 都只列出 `ROOT`、`VISIBLE`、InFlow 30×30 的框、`TAIL`。`SHOULD_NOT_LAYOUT` 没有进入 reader。`glyph_count=15`，与这三段可见字符串的字形数一致。`bevy_text` 警告：`InlineBox` 祖先下的 `TextSpan` 不会进入文本布局。这次截图 `white=0`（整张是清屏色）。 |
| 11 | `22-item11-pick-box.log`，`23-item11-pick-glyph.log` | ran | 光标放在框中心（物理约 (157, 95)）时，`HoverMap` 命中文本根 `432v0`（reader 里 `text=""`），不是 `InlineBox` 实体 `434v0`。光标放在 `glyph0`（物理约 (51, 102)）时命中 `LEFT` 所在的 `433v0`。 |
| 12 | `03-item12-citation.log` | ran | 例子页 `https://bevy.org/examples/ui-user-interface/inline-image/`（HTTP 200，18366 字节）里有 1 个 `blob/latest/.../inline_image.rs`，0 个 `blob/v0.20.1`。抓取当时 GitHub API 对 `v0.20.1`、`latest`、`main` 返回的都是 blob `71b82d44a759c7893665c549dcca46eab35b6bb6`、1647 字节。本地文件与 v0.20.1 的 blob 相同。`latest` / `main` 与这个 blob 相同只是这次 API 的返回值。 |

`04-cargo-build-examples.log` 退出码 0，`cargo build --examples` 编过 `inline_image` 和 `probe`。

## 许可

MIT。见 `LICENSE`。
