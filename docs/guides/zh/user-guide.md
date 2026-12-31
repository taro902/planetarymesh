# PlanetaryMesh 用户指南

## 项目目标与简介

PlanetaryMesh 是一个无需安装的去中心化分布式计算运行时，直接运行在普通消费级网页浏览器中。系统结合 WebGPU、WebAssembly、WebRTC、WebTransport 与源私有文件系统 (OPFS)，在不信任远端设备的前提下聚合全球浏览器算力，完成可验证的科学计算与神经网络推理任务。

本项目不包含任何用户追踪器或广告脚本，由 Anonymous Author (Independent Systems Contributor) 严格匿名发布。

## 浏览器环境要求

- 支持 WebGPU、WebAssembly SIMD 与原子操作、跨源隔离 SharedArrayBuffer (启用 COOP/COEP/CORP 响应头) 及 OPFS 的现代 Chromium 内核浏览器、Firefox 或 Safari。
- 普通家庭宽带、光纤、Wi-Fi 或 5G 移动网络即可运行，无需手动配置路由器端口转发。

## 零安装快速上手

1. 在启用 HTTPS 与跨源隔离的浏览器标签页中打开 PlanetaryMesh 应用。
2. 启动后的前 20.0 毫秒内，运行时自动完成 5 阶段硬件微校准，检测计时器精度、内存带宽与 WebGPU 能力。
3. 接入点对点网络后，节点会根据本地校准结果与您设置的安全上限自动接收并执行可验证的计算分片。
4. 默认后台工作模式不加载任何可视化界面 (0 字节 UI 开销)。需要实时监控时可按需延迟加载科学可视化驾驶舱。

## 使用 WebGPU 科学可视化驾驶舱

驾驶舱采用按需加载设计 (Brotli-11 压缩上限 48 KiB，实测 46,292 字节)，每帧 GPU 渲染上限锁定在 300 微秒 (60 Hz 下仅占 1.80%)，切换或隐藏标签页时立即降至 0 微秒。顶部状态栏显示 `COOP/COEP`、`SAB 5.1 MiB` 与 `WASM 73 fn` 三项运行指标。

- 数字键 1 至 5：切换五个工作室观察视图 (Poincare、地球、LatticeFold+、SAB 总线与混沌故障)。
- 快捷键 A：循环切换 `OPT`、`ASCII` 与 `SPLIT` 视口模式。
- 快捷键 T：循环切换 `Studio Dark`、`Studio Light` 与 `Gruvbox` 主题。
- 快捷键 V：切换至 `WASM` 检查页并运行基于 `73` 个 WASM C-ABI 导出函数的实时 `Verify Suite` (涵盖 ZK-Sumcheck、LatticeFold16、带正常/篡改切换的 PQ-Ratchet、128 字节 RLN 罚没凭证、Gilbert-Elliott FEC 以及 `<= 300 us` Roofline 分块选择)。
- 快捷键 F：注入受 WASM 隔离的测试故障，并在飞行记录仪中检查 `FNV64=` 摘要与 `Export JSON` 导出功能。
- 快捷键 K：展开或收起舞台命令抽屉。
- 快捷键 P：在球面轨道地球仪与 2D Equal-Earth 等积投影之间平滑切换。
- 快捷键 R：重置相机视角与缩放比例。
- 空格键：立即暂停或恢复全部本地计算任务。
- 顶部语言选择器：支持印尼语、英语、简体中文、日语、西班牙语与德语实时切换。

## 本地设备安全上限控制

右侧面板提供四项硬性本地硬件保护滑块以及一键暂停开关：

- GPU 显存上限 (128 MiB 至 4,096 MiB，默认 512 MiB)：限制本地 TLSF 显存分配器的最大占用。
- 温控与占空比上限 (20% 至 85%，默认 60%)：控制计算负载占空比，防止笔记本过热或手机降频。
- 网络带宽上限 (1 Mbps 至 100 Mbps，默认 15 Mbps)：防止点对点数据通道占满家庭网络。
- OPFS 本地存储配额 (64 MiB 至 2,048 MiB，默认 256 MiB)：限制 LRC(8,4,2) 纠删码分片的本地磁盘占用。
- 暂停计算按钮：无需关闭标签页即可立即将本地计算 GPU 占用降至 0%。

## 隐私保护与密码学完整性

- 敏感推理任务通过三方复制秘密共享 (RSS)、SPDZ 主动认证码以及常量时间 Dual-PRF ML-KEM-768 纪元棘轮 (1,120 字节载荷，支持隐式拒绝与泄露后安全恢复) 保护提示词与模型权重，单个被攻破的浏览器无法窃取明文信息。
- 所有计算结果均经代数与密码学验证；同一纪元内的双签行为会生成可验证的 128 字节 RLN 罚没凭证 (`PMSL`) 并触发 DAG 自动隔离。
- `v1.2.0` 版本由七套验证工具的 140/140 机器验证形式证明文件 (另加 1 份结构审计 EasyCrypt 规范)、54/54 个 Chaos FMEA 场景以及确定性离线证明归档包提供保障。
- 系统坚持严格匿名原则，无账号体系、无行为统计、无外部追踪请求。

## 常见问题排查

- 未检测到 WebGPU：请升级浏览器并确认硬件加速已开启。驾驶舱将自动切换至纯数值 SharedArrayBuffer 遥测模式。
- SharedArrayBuffer 不可用：请确认站点返回了 Cross-Origin-Opener-Policy same-origin 与 Cross-Origin-Embedder-Policy require-corp 响应头。
- 新节点信誉爬升期：新节点初始信誉为 0.05，连续诚实运行 77 个纪元 (约 6.42 小时) 后达到 0.70 信任阈值。
- Safari 自动清理本地缓存：若本地 OPFS 页面被系统回收，LRC(8,4,2) 修复协议会自动从邻居节点重建缺失分片。