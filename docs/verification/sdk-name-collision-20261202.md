# 新名称公开查重记录（2026-12-02）

来源：决策人 2026-12-02 令——名称查重直接开始，作为启用改名的前置。对象是[命名定案](../ROADMAP.md)里的产品线名 Applied Machine Vision（简称 AMV，标语 Machine Vision, Applied.）与两个 SDK 名 AM-Capture（落地文件 `am_capture.dll`）、AM-Vision（落地文件 `am_vision.dll`）。只读检索，不改源码、规则与已发布制品。决策人同日同意调整方向（AM-Capture 照用、AM-Vision 只留作文件名、产品线名与标语更换），具体名称经第二轮查重后另定；定案前公开名称与文件名不变。第二轮（调整方向后的新名称查重与选定）见文末。

## 结论

| 名称 | 结论 | 一句话依据 |
| --- | --- | --- |
| AM-Capture | 可启用（中低风险） | 软件包仓库、GitHub、文件名均无同名；同领域有近名（微软 AmCap 采集样例、Pinnacle「AM Capture」工具），检索会撞，无权利冲突证据 |
| AM-Vision | 原样不可启用 | AM-Flow 公司的「AM-Vision」是工业视觉领域在售的商业产品，产品族命名同为 AM-Xxx 结构；同名检索结果几乎全是它，GitHub 账号 `AM-Vision` 也已被注册。文件名 `am_vision.dll` 本身无冲突，受影响的只是产品名 |
| Applied Machine Vision | 需调整 | 美国有两家同名公司（匹兹堡的 Applied Machine Vision Inc、德州 Katy 的 Applied Machine Vision Technologies LLC），且是行业通用短语 |
| AMV | 只宜作内部简称 | 机器视觉行业无同名知名主体，但对外检索被 Anime Music Video 主导 |
| 标语 Machine Vision, Applied. | 建议改写 | 与英国机器视觉集成商 Fisher Smith 机器视觉页的小节标题仅大小写不同 |

事先放弃标准（查重前定）：(a) 相关类别（软件、机器视觉、相机采集）有同名注册商标且权利人在营——未确认命中，但官方商标库未查成，这一条只到搜索引擎索引一层；(b) 机器视觉或工业相机领域有知名公司或产品完全同名——AM-Vision 命中；(c) 同领域有高知名度的同名开源项目或软件包——未命中。

## 证据

检索日 2026-12-02。「直读复核」指直接读取来源页核对原文；「检索」指经搜索结果或接口查询取得、未逐条二次复核。

| 名称 | 维度 | 命中 | 来源 | 复核 |
| --- | --- | --- | --- | --- |
| AM-Vision | 商业名称 | AM-Flow 的「AM-Vision」：AI 零件识别系统，页面写明用于注塑、压铸、机加工等产线的在线识别，与 AM-Sort、AM-Logic、AM-Feed 等构成产品族 | [am-flow.com/products/am-vision](https://am-flow.com/products/am-vision) | 直读复核 |
| AM-Vision | 开源平台 | GitHub 账号 `AM-Vision` 已注册（2024-07 创建，无公开仓库） | [api.github.com/users/am-vision](https://api.github.com/users/am-vision) | 直读复核 |
| AM-Vision | 商标 | AM360（澳大利亚）持有「AM-Vision®」，用于装饰墙板，跨类别 | [am360.au/am-vision](https://am360.au/am-vision) | 直读复核 |
| AM-Vision | 文件名 | `am_vision.dll` 在本机系统目录、Program Files 与网络检索中均无命中 | — | 检索 |
| AM-Capture | 软件包与仓库 | PyPI、npm、crates.io、NuGet 均无同名包，GitHub 无同名仓库 | 各库接口查询 | 检索 |
| AM-Capture | 近名 | 微软 AmCap（`amcap.exe`，DirectShow 采集样例）；Pinnacle Studio 14 的「AM Capture」 | [kb.corel.com/126056](https://kb.corel.com/126056) | 检索 |
| AM-Capture | 文件名 | `am_capture.dll` 无命中；近名只有街机生态的一个组件 | — | 检索 |
| Applied Machine Vision | 商业名称 | Applied Machine Vision Inc（匹兹堡）；AMVT（Applied Machine Vision Technologies LLC，2009 年成立，光学分选设备分销商） | [amvt.net/about](https://www.amvt.net/about) | AMVT 直读复核，另一家检索 |
| Applied Machine Vision | 软件包与可搜索性 | 四库与 GitHub 无同名；短语本身是高校课程名、行业奖项名与论文常用语 | 检索 | 检索 |
| AMV | 可搜索性 | 检索结果由 Anime Music Video 主导，另有装甲车、大气运动矢量等义项 | [en.wikipedia.org/wiki/Anime_music_video](https://en.wikipedia.org/wiki/Anime_music_video) | 检索 |
| 标语 | 相同短语 | Fisher Smith 机器视觉页「Related Case Studies」小节标题为 Machine vision, applied. | [fishersmith.co.uk/machine-vision](https://fishersmith.co.uk/machine-vision) | 直读复核 |

## 未查成与边界

- 官方商标检索全部未查成：USPTO（接口无响应）、WIPO Global Brand Database（人机验证）、EUIPO/TMview（访问拦截）、Justia Trademarks（403）、中国商标网（验证码与登录）。因此「未检出注册商标」不等价于「无注册」——这是本记录最脆弱的假设；正式启用任何名称前，须人工查中国商标网与 USPTO。
- 检索结果随时间变化，本记录只代表检索日的情况。
- 决定结论的四处命中（AM-Flow 产品页、GitHub 账号、AM360、Fisher Smith）与 AMVT 公司页已直读复核；其余条目是单通道检索。
- 产品线名的替换候选本次未检索。SDK 名的替换方向（保留 AM- 前缀）有三个候选在软件包仓库与 GitHub 上初筛无占用，不进公开文档——未注册的候选名先不对外。

## 第二轮：调整方向后的新名称（2026-12-02）

决策人同意调整方向后，按同一套放弃标准对替换名再查一轮，给出三套完整命名，由决策人选定一套。决定性结论逐条直读来源页复核；软件包仓库与 GitHub 用接口查询。

| 名称 | 结论 | 依据 |
| --- | --- | --- |
| Applied Machine Perception（选定，产品线名） | 通过 | 未检出同名在营公司或产品；四库与 GitHub 账号无同名；同形域名未解析到站点。搜索会落到通用的「机器感知」页面 |
| AM-Percept（选定，推理 SDK 名） | 通过 | 四库与 GitHub 账号无同名；未检出同名产品或公司；近义命中只有神经科学文献里 apparent motion percept 的缩写 |
| AM-Infer（备选推理 SDK 名） | 通过 | 四库与 GitHub 账号无同名；未检出同名产品或公司；同形域名是一个无关的个人页 |
| Astra Machine Vision、Amber Machine Vision、Anvil Machine Vision（备选产品线名） | 通过 | 精确检索零命中；四库与 GitHub 账号无同名；同形域名未解析到站点 |
| AM-Capture | 维持可用 | 第一轮结论不变 |

出局名单（命中放弃标准 b）：Apex Machine Vision（波兰一家同名机器视觉代理商在营）；Aurora Machine Vision（斑马技术的 Aurora 机器视觉软件主导检索）；Atlas Machine Vision（LUCID 的 Atlas 相机系列主导检索）；Applied Machine Intelligence（已有同名公司）；AM-Sight（amsight GmbH，增材制造质量管理软件）；AM-Insight（AM Insight Asia 等多家）。

标语逐字检索：「Perception, applied.」只出现在更长的学术与职位名称里，无品牌使用；「Clarity, captured.」与 Eventide 的宣传活动同名，弃用。

**选定（决策人 2026-12-02）**：产品线 Applied Machine Perception（应用机器感知，简称 AM，只在内部使用），标语 Perception, applied. / 机器感知，应用为本；采集 SDK AM-Capture，推理 SDK AM-Percept。DLL 文件名不变。

未核实项：中文名与中文标语没能在国内搜索引擎完成检索（返回页面无法解析）；官方商标库人工核查仍是正式启用的前置。

## 证据位置

`.local/evidence/sdk-v086-release-20261202/`（本地，不入库）：查重报告 `name-collision-report-20261202.md`、直读复核取回的页面与接口读数（`93-*`、`94-alt-name-screen.txt`）。
