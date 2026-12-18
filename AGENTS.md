# AGENTS.md

指导在本仓库生成和修改代码。本仓库是一个基于 `gpui-kit = "1"` 的 Rust 桌面应用 workspace，代码要求**手动依赖注入**，工程结构遵循 **gpui-kit 官方推荐的按业务能力组织 crate** 的规范。

规范来源（写代码前以这些文档的当前版本为准）：

- GPUI Kit 设计指南（中文）：<https://gpui-kit.com/zh-CN/docs/design-guides>
- GPUI Kit 编码指南（中文）：<https://gpui-kit.com/zh-CN/docs/coding-guides>
- API 文档：<https://docs.rs/gpui-kit>

文档中「必须」表示生命周期、正确性或生态约束；「应该」表示默认架构，偏离时需要有具体理由。

## 设计原则

- 先清晰，后个性；先组合，后发明；先 token，后数值
- 桌面约定优先于网页惯例：保留键盘操作、窗口框架、菜单、密集数据视图、可调整区域、持久导航
- 状态必须可见：静止、悬停、按下、打开、焦点可见、选中、禁用、加载、错误九种状态都要设计，状态不能只靠颜色表达
- 几何表达包含关系：间距、圆角、层级和对齐轴由主题档位与共享 owner 产生，不用散落字面量
- 反馈必须真实：加载、提示与动效解释实际状态或变化，遵守 reduced motion；只有结果本身不可见时才补充成功提示
- 页面结构由用户任务决定：先写清主要任务、对象、必须可见的操作、决策所需信息与空/加载/错误/只读/无权限状态，再选控件

## 仓库现状

| crate | 角色 |
|---|---|
| `crates/remind_me` | 应用 crate（`default-members`），当前是单窗口 + 单根视图的 app shell |
| `crates/auto_update` | 通用自动更新库（基础设施），可被任意 gpui-kit 应用复用 |
| `crates/auto_update_helper` | 更新安装助手独立 bin |
| `crates/utils` | 共享能力：系统语言探测、启动子进程 |
| `crates/assets` | 打包资源占位（图标），运行时资源统一走 `gpui_kit::assets::AllAssets` |

其余事实：workspace 统一在根 `Cargo.toml` 的 `[workspace.dependencies]` 管理依赖版本与内部 path 依赖；`edition = "2024"`；无 `[features]`；`locales/` 位于仓库根；TOML 由 `tombi` 格式化；行尾 LF。

## 文件结构与边界

按业务能力组织 crate，依赖只向下。分层职责：

- app shell：组合窗口与 feature crate，不承载具体 feature 逻辑
- feature crate：在同一公开边界内组织 model、service、view、command、dialog 与 workflow
- app component：跨 feature 复用且带领域语义的模式
- gpui-component：带主题的通用 UI；gpui-base：不带产品表现的可复用行为与 geometry

官方骨架（本仓库沿用 `crates/remind_me` 作为骨架里的 `app/`）：

```text
crates/
├── remind_me/                # app shell：组合窗口与 feature，不承载具体 feature 逻辑
│   └── src/main.rs
├── <feature>/                # 一个业务能力一个 crate
│   └── src/
│       ├── lib.rs            # feature 的公开边界
│       ├── model.rs          # model Entity（需要时再拆 service.rs）
│       ├── commands.rs       # Action 与命令策略
│       ├── <feature>_view.rs # Render view
│       └── <name>_dialog.rs  # feature 拥有的 dialog
└── utils/                    # 共享能力（有明确 owner，避免大杂烩）
```

规则：

- **禁止**在 `crates/remind_me/src` 下建立全局的 `models/`、`views/`、`modals/`、`commands/` 目录，按能力就近放置文件
- 小能力先留在 module 中（如现有的 `app.rs`、`update.rs`、`constants.rs`），当状态、生命周期或公开边界值得独立维护时再拆 feature crate，并同步根 `Cargo.toml` 的 `members`
- feature 私有 dialog 属于该 feature；只有可复用 Dialog 基础组件属于 UI library
- `lib.rs` 跨边界只暴露有意公开的 Entity 类型、handle、领域 ID、command、event、interface；model 字段和实现 module 保持私有
- 依赖形状只能是 `remind_me ──▶ <feature> ──▶ utils`；feature 不得反向依赖 app shell，也不得访问另一个 feature 的私有 module；需要协作时把真正共享的契约放到两者下层共享 crate，或显式单向依赖
- 共享 crate 有清晰用途和真实 owner，禁止循环依赖与无所不包的 shared crate；不为每个页面或 helper 建 crate
- `crates/auto_update` 是通用库：应用专属值（版本地址、公钥、helper 路径、Inno Setup 参数、目录布局）只能留在 `crates/remind_me` 的 `constants.rs` / `update.rs`，通过 `AutoUpdateConfig` / `InstallerConfig` 注入，不得硬编码进库
- 每个模块一个主要职责；组件 module、state、event 与对应测试放在一起变化
- 新依赖加进根 `[workspace.dependencies]`，crate 内写 `dep.workspace = true`

## 手动依赖注入

不引入 DI 框架、容器、provider 宏或注入式 trait。依赖全部通过显式代码在组合根装配，并沿构造参数、结构体字段和少量明确的 Global 传递。

### 组合根

唯一的组合根是 `crates/remind_me/src/main.rs` 的 `application().run(...)` 回调，顺序固定：

1. 日志与 i18n 初始化
2. `gpui_kit::init(cx)`（必须在创建组件 view 前、开窗前、只调用一次）
3. 各模块级 `init_*` 函数装配应用级服务
4. `open_window`，在闭包里构造根视图；每个窗口第一层必须是 `Root`

```rust
gpui_kit::init(cx);
update::init_auto_update(cx);

gpui_kit::open_window(options, cx, |window, cx| {
    cx.new(|cx| RemindMe::new(window, cx))
})
```

### 注入方式与优先级

1. **构造参数注入**：`View::new(window, cx, ...)` / `Model::new(config, cx)`，需要什么参数就显式传入
2. **Entity handle 注入**：协作方之间传 clone 后的 `Entity<T>` / `WeakEntity<T>` / 小型 handle 包装，不复制大 `Vec` 或集合；跨 feature 边界只传公开 Entity 类型、handle 或领域 ID
3. **Global 注入**：只有全应用唯一且跨窗口/跨 feature 共享的服务或 registry 才用 Global；单个 feature 的 model 不升级为 Global

Global 的固定写法（参考 `crates/auto_update/src/updater.rs`）：

```rust
struct GlobalAutoUpdater(Entity<AutoUpdater>);
impl Global for GlobalAutoUpdater {}

impl AutoUpdater {
    /// 创建更新器并注册为全局单例，返回持有的 Entity handle
    pub fn init(cx: &mut App, config: AutoUpdateConfig) -> Entity<Self> { /* cx.set_global(...) */ }
    pub fn global(cx: &App) -> Option<Entity<Self>> { cx.try_global::<GlobalAutoUpdater>().map(|g| g.0.clone()) }
}
```

视图侧在 `new` 中**一次取好依赖并保存为字段**，不在 render 或事件回调里临时抓取全局：

```rust
pub struct RemindMe {
    _appearance_sub: Subscription,
    _update_sub: Subscription,
    updater: Entity<AutoUpdater>,
}

impl RemindMe {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let updater =
            AutoUpdater::global(cx).expect("init_auto_update must be called before open window");
        let _update_sub = cx.subscribe(&updater, |_, _: Entity<AutoUpdater>, _: &AutoUpdateEvent, cx| cx.notify());
        // ...
    }
}
```

### 禁止与约束

- 只有应用级 service / registry 才在模块 `init_*` 中 `cx.set_global`；单 feature 使用的 model 不设为 Global，随 owner 持有
- 初始化顺序契约写在 `expect` 文案里，用英文单句（如 `init_auto_update must be called before open window`）
- 不在 render 中构造依赖、启动无条件副作用或反复重建 Entity / Subscription / FocusHandle / 昂贵 data structure
- 不为「以后可能替换」增加 trait / 包装类型；只有当存在第二个真实实现、或测试确有替换需求时才抽象，能用字段替代的包装类型直接用字段
- 不把 `&mut Window`、`&mut App`、`&mut Context<_>` 保存到调用之外，只保存 typed handle（`Entity`、`WeakEntity`、`FocusHandle`、scroll handle 或领域 ID）
- 订阅必须有明确 owner：保存在视图字段（`_xxx_sub: Subscription` 或 `_subscriptions: Vec<Subscription>`），仅保活字段加下划线前缀；不得只把 handle 存在初始化局部变量或 render 局部变量中（会被过早 drop）
- `Subscription::detach()` 会放弃取消订阅的 handle：只用于确实一次性的订阅，默认不 detach 随 view 存续的订阅；在长寿命 emitter 上反复 detach 会使 callback 持续累积
- observe/subscribe 内部使用弱 handle，但 callback 若额外捕获本 view 的强 handle 仍会闭合所有权环；排查 view 无法释放时优先检查强 Entity 环、捕获强 view handle 的 callback、已 detach 订阅或超出预期生命周期的 Task
- 父级强持有子 `Entity<T>` 时，子回指父级必须用 `WeakEntity<T>`；`upgrade()` 返回 `Option`、其 update 返回 `Result`，失败按正常生命周期处理
- 重复执行的异步任务 handle 存在 owner 字段上，随 owner 释放取消，默认不 detach；任务不应延长已关闭 view 生命周期时 capture 弱 entity；任务完成只 `cx.notify()` 一次
- 通知纪律：读取或派生值不 notify；不在 render 中无条件 notify（会永久重绘）；形成同一 invariant 的字段一次更新只 notify 一次；只 notify 最窄 owner
- 同一逻辑桌面命令只建模一次，四处入口（Toolbar Button、DropdownMenu/ContextMenu、菜单栏、快捷键）分发同一 Action 或调用同一 owner method；label、icon、shortcut、enabled state 尽量来自同一 command policy；Menu 拥有 navigation 与 dismiss，feature owner 拥有命令是否允许与实际执行内容
- 文本输入、selection、filter、controlled popup 等双路径场景同步外部值时不能再通过 user callback 回传；用 origin / revision 或 coherent snapshot 保证一次逻辑变化只报告一次；callback 可能同步关闭、替换或更新当前组件时调用路径必须可重入

## 组件与 UI 规范

### 组件与渲染

- 轻量值类型 UI 默认用 `RenderOnce`；只有需要跨 frame 状态、订阅、异步、自有生命周期或 retained identity 时才用 `Entity<T>` + `Render` view；不要把每个视觉 fragment 都做成 Entity
- `RenderOnce` 的 `render` 不保证每个显示帧都调用；`Entity<T>` 由 owning view 持有，禁止在每次 render 里重建
- `gpui_kit::init(cx)` 在开窗前只调一次；`Root` 必须是窗口的第一层且每窗口只有一个（协调 dialog、sheet、notification、tooltip/menu layer、modal focus restore、focus trap 与窗口级文本选择），禁止绕过 Root 构建 UI。当前 `RemindMe` 仅用 `TitleBar` 尚未接入 Root，**在新增任何 overlay 类组件或窗口级焦点恢复之前必须先按官方示例接入 Root**
- 状态放在能保持其正确性的最窄 owner：domain state → model 或 feature view；transient view state → 绘制它的 view；reusable behavior state → 组件自己的 state；少量 element-local state → GPUI keyed state；共享 application service → Global
- 普通勾选/选择用受控值（controlled value）：传入当前值、回调只表达意图，owner 更新后 render，不建立第二份隐藏真相；改变渲染结果后调用 `cx.notify()`；语义通知用 `cx.emit(...)`；生命周期跟随用 `subscribe` / `observe`
- 跨 frame 持久保存或存在 callback 闭包中的 UI 文本（label、title、placeholder、反序列化得到的不可变文本）用 `SharedString`：稳定文本存在所属 View / Entity 中，构建元素时 clone 这个 handle，禁止每次 render 反复 clone `String`；可变编辑缓冲与格式化构建阶段用 `String`，单次调用内临时只读用 `&str`；API / JSON 响应在反序列化边界就定义为 `SharedString`，保留收到 transport 值，派生或格式化展示文本放在单独的领域 / View model
- 重复元素使用稳定领域 ID（如 `("delete-reminder", id)`），同一控件重复出现时以 owning object 作 namespace 拼接 child ID；不使用翻译标签、可变 index 或 render 中生成的随机 ID；ID 改变即 UI identity 改变，状态 reset 必须是有意行为；transition channel、overlay token、scroll handle、persistence ID 遵循同一规则
- `render` 保持声明式：只读取状态、派生展示值、组合元素，提取有意义的 `render_<region>` helper；领域操作、parsing 与复杂 mutation 放入具名方法；分支代表不同 interface 时用普通 Rust control flow，小的条件修饰用 `.when(...)` / `.when_some(...)`
- 应用提供的 render callback（List item renderer、menu builder、dock panel renderer）必须无副作用：可能因 measurement 或 redraw 被多次调用，禁止在其中执行业务操作、追加数据或注册无界 subscription
- 优先组合 GPUI Kit 标准语义组件与 fluent traits（`Sizable`、`Disableable`、`Selectable`、`ButtonVariants`、component builder），先使用标准 semantic component 再考虑自定义 surface；不用普通 `div` 重造 menu/select/dropdown/command palette（会丢失 item geometry、focus transfer、键盘导航、selection、disabled、dismissal 与 accessibility contract），也不穿透任意后代设置样式或模仿“近似”标准组件的弹出层；标准组件无法表达可重复的合理模式时改进其显式 API
- 变体按语义使用：`primary` 只留给决策区域中明确的默认提交（通常也是 Enter 执行的操作），不因操作唯一、频繁或位于工具栏而自动成为主按钮；`danger` 表示破坏性提交；`ghost` 用于低强调工具栏操作；variant 保持少而有意义，不为每个 call site 增加 variant
- Badge / Alert 保持语义且稀缺：Badge 只用于有助快速扫描的短 state / count / classification，大多数保持 neutral，只有真实表达 success / warning / danger / info 才用 semantic variant；Alert 只用于当前任务中需要立即注意的重要异常，不用作普通 description、tip 或空白容器的装饰
- Link 只用于外部 URL、网页文档、Email 地址，使用手形 cursor；应用内导航（sidebar row、tab、breadcrumb、list item、切换 workspace）使用对应原生 component 或 Button / Action；命令用 Button（outline / ghost / 图标）或 Action；仅图标按钮始终需要无障碍名称，只在含义、范围或快捷键需要解释时加 tooltip
- Tooltip 用于补足信息（陌生符号、模糊作用范围或未在别处展示的有用快捷键），不重复显而易见的操作

### 样式与布局

- 颜色一律从 `cx.theme()` 按语义角色取（`background` / `foreground`、`group_box` / `popover` / `sidebar` 及对应 foreground、`muted` / `muted_foreground`、`primary`、`danger` / `warning` / `success` / `info`、`border` / `input` / `ring`），**禁止**手写 hex、`rgb/rgba/hsla`；缺少 role 时补入产品 theme / token 层，不在 call site 嵌入 palette value；raw color 只属于主题定义或经审查的 data / raster 内容
- 新的应用自有表现优先使用 `Theme::semantic_tokens()`（通用 color role、radius、spacing、typography、shadow scale，故意不含 component-specific 名称）；legacy token 保留兼容，但不再作为每个 application widget 的 extension point
- 主题修改只走 `Theme::update(cx, |theme| ...)`，禁止只用 `Theme::global_mut` 改单个字段（会导致 colors 与 tokens / base projection 不一致）；`Theme::apply_semantic_tokens(...)` 不保存 custom spacing / elevation scale，`Theme::spacing_tokens()` 只投射固定默认 scale，需要自定义 spacing scale 时应用必须自行持有完整 `SemanticThemeTokens` snapshot 并一致提供给 component
- 布局用 rem helper（`p_2()`、`gap_3()`、`w_64()`、`text_sm()`、`h_8()`、`size_4()` 等），**禁止**在应用 UI 中直接 `px(...)`（仅物理 / 平台边界、测量几何、主题定义本身可例外且必须记录，如 one-device-pixel hairline、platform window inset、bitmap dimension、hit-test tolerance）；每个直接 `px(...)` 和 raw color 都视为 review finding
- rem 缩放：`Root::render` 调用 `window.set_rem_size(cx.theme().font_size)`，theme base font 是 rem-based design scale 的基准；zoom 通过更新 base font 并 refresh window；不要让固定高度 Button 或未失效的 virtual-list measurement 破坏缩放（type、whitespace、control、icon 一起响应）；自定义组件若混合 rem 文本与 fixed-px padding / icon geometry 必须记录为何该部分不 zoom；从 resolved layout 得到的 cache 必须把 `window.rem_size()` 纳入 invalidation key（含 wrapped row height、text layout、virtual-list measurement、popup / dialog geometry、text 推导的 icon size、canvas metric）；区分 interface zoom 与 Dock panel zoom（Dock zoom 不改变 window rem）
- 间距使用紧凑重复 scale：label↔control < 两个 group 距离 < 两个 section 距离（约 2 / 4 / 8 / 12 / 16 / 24 / 32）；先分内部与外部（组件 padding 由组件拥有，组件间 gap 由父容器拥有）；不重复 padding（panel inset 内的 card 不再无条件增加整层 padding）；优先使用组件 `Size`（xsmall / small / 默认 medium / large）而不是孤立高度，只改外框高度通常是不完整的；`compact` 只用于 toolbar 与数据密集界面，不作全应用默认
- 圆角使用有限主题档位（sm / md / lg / xl 及更大表面档位），不为每个元素发明新数值；大容器可比内部控件用更柔和档位；嵌套表面同心（`inner radius ≈ max(0, outer radius − inset)`）；普通矩形圆角明显小于短边一半，`radius_full()` 只用于有意的圆形与胶囊，提示框不应意外变成胶囊；分段控件是一个完整轮廓，两端顺容器内侧圆角，中间分段保持直角；不要假定父级圆角自动裁剪后代，给内层相应圆角或裁剪并用高对比背景在明暗主题下检查，裁剪方式必须保留向外绘制的 focus ring
- 表面与层级：elevation 用于解释叠放关系而非重要程度；基础窗口保持平面，区域由背景差异与 separator 划分；popover、menu、dialog、notification 可逐级增强阴影，不要给每张 card 加阴影；避免卡片嵌套卡片，多数桌面区域只需背景、hairline 边界与有意图的留白；同类 surface 采用同一种处理（复用 GPUI Component 的 popover surface 语义，不用无关 border / shadow 字面量近似）
- 一个局部区域只需要一个清晰重点；层级先用字号、字重、间距与分隔线建立，再考虑颜色与容器；状态色不作装饰，不只依赖颜色表达含义；自定义表面必须在明暗主题与自定义主题中验证，不假设 foreground 一定是黑色或 background 一定是白色
- 对齐与比例：同层元素共享 alignment spine（共享 leading / trailing edge、baseline、center line、固定功能 lane）；sibling region 使用相同 content inset；跨 row 与 section 共享 column geometry；只有真实 hierarchy、containment 或 disclosure 才引入 indentation，nested level 结束后准确回到 parent spine；optional content 出现 / 消失不推动其余 label；精确对齐与重复 gap 是质量 invariant，相等关系来自同一个 rem helper、spacing token、grid definition 或 shared component inset，两条 edge 或两段 spacing 相差一个 rendered pixel 也是 defect；验证 resolved bounds 时在代表性 window size、zoom level 与 display scale factor 下检查，不把测得差值写成 raw `px(...)` 微调，应修复共同 owner；混合字号按文字 baseline 对齐，可比较数字右对齐，行尾 action 与 disclosure indicator 用固定宽度 lane，hairline 由边界所有者绘制，只有两侧确实分别拥有相反边缘才用 `justify_between`
- `h_flex()` 会在交叉轴居中子元素，`v_flex()` 默认 stretch；行里放列需要 `items_stretch()` 或给列 `h_full()`；可收缩的弹性子元素加 `min_w_0()` / `min_h_0()`；主要工作区用 `flex_1()` 消费剩余空间
- 滚动：每个 scrollable region 只有一个 owner；滚动条属于实际滚动区域并贴住面板 / 编辑器 / 窗口尾端边缘，内容内边距放在 scroll owner 内部，禁止用带内边距的容器包住 scroll owner；不要滚动整个窗口，只滚动真正发生 overflow 的区域；滚动、虚拟列表、表格与 Dock 使用 `Scrollable`、`VirtualList`、`Table`、`DockArea`，不用多层 div 重做行为；`Scrollable` 附着在拥有完整面板、编辑器或窗口 viewport 的 element 上；`overflow_hidden()` 会裁掉向外绘制的 focus ring，优先让布局留出空间，不能为简化 overflow 牺牲键盘焦点可见性
- 可调整窗口变窄时优先级：保留主要任务 → 可调整区域达到有文档的最小值 → 折叠次要 label 或 inspector → 低频操作移入 menu → 只滚动 overflow 区域；隐藏操作时必须提供另一条路径；Sidebar 定义最小、首选与最大宽度；Master–detail 中 collection 仍可扫描、detail 消费剩余空间；Inspector 与辅助 sheet 默认不遮住主要对象；Dialog 宽度由决策复杂度决定，只用于短而聚焦的决策，复杂工作进入独立页面或窗口；split 若表达用户工作习惯应持久化且恢复后按当前窗口重新 clamp
- 测量只在普通 layout 无法表达关系时于 prepaint 观察 bounds，measurement 与 geometry 放在拥有行为的层，共享 geometry（popup flip、viewport clamp）集中实现；prepaint 不每 frame 修改无关 application state；measured data 带 frame / revision，font、rem、width、theme、content 改变后必须失效

### 交互、焦点与命令

- 控件要设计静止、悬停、按下、打开、焦点可见、选中、禁用、加载、错误状态；选中状态是信息模型的一部分（tab、分段选择、可选行、筛选项、导航入口持续显示选中），由条目自身表面表达（选中填充、更强前景、更重字重）而非左侧竖条或单侧边框；拥有弹出层的 trigger 在弹出层关闭前保持按下 / 打开外观；样式生效优先级：instance style → active semantic state → disabled → GPUI runtime interaction refinement
- 原生控件（Button、Checkbox、MenuItem、Tab）用默认箭头 cursor，只有 link 用手形；cursor 只是强化 affordance，不能替代可见状态与 accessibility role；hover 应克制且不能成为唯一线索；破坏性或关键操作不能只在 hover 时存在，行内 hover 图标只能是快捷入口，同一命令必须在菜单栏 / toolbar / context menu / 键盘等处仍可到达；Context menu 不能是 essential command 的唯一入口
- 键盘交互：拥有键盘交互的 Entity 保存 `FocusHandle`，`key_context` 与 `on_action` 挂在同一 focused region；被 track 的 handle 必须自己声明 `cx.focus_handle().tab_stop(true)` 或 `.tab_index(n)`（元素自身的 `tab_index` / `tab_stop` 不作用于传给 `track_focus` 的 handle）；无状态组件可在 render 中通过 `window.use_keyed_state` 建 handle（keyed state 跨帧保留，Tab 顺序稳定）；不在 render 中无条件 request focus；绘制清楚的 focus_visible 状态
- Composite widget 完成完整 navigation model（方向键、适用时的 Home / End / Page、confirm、cancel 与 Tab）；先 `cx.bind_keys` 再 `cx.set_menus`（`set_menus` 固化当时 keymap），keymap 变化（用户 keymap 文件、切换语言重建菜单）后再次调用 `set_menus`
- Overlay 打开时转移 focus，关闭后恢复到仍有效的原目标或 trigger；nested overlay 从最上层关闭，快速 close / open 不能把 focus 恢复到正在关闭的中间 surface；Escape 关闭最上层可关闭 surface；避免 overlay 叠 overlay
- 选择能承载当前决策的最小 surface（tooltip、popover、menu、notification、dialog、alert dialog、sheet）；overlay action 必须指向 overlay 实际展示的 object / state，不适用 action 应隐藏或 disabled 并说明原因；footer 不是 capability 收纳区，每项都要回答对象是什么、为何现在可用、影响什么 scope、执行后哪个 visible state 改变
- 可逆低风险操作不用 confirmation dialog（优先 undo 或临时 notification）；严重且不可撤销才用 AlertDialog，确认文案写出具体对象与后果；操作进行中禁用重复提交、保留用户输入并在操作附近显示结果；加载表现必须对应真实等待，只有内容确实加载且轮廓已知时才用骨架图
- 只在 nested interaction 确实必须阻止 parent 处理同一 event 时才 stop propagation，禁止无差别阻止（会破坏 menu、selection、drag 与 window command）

### 异步与错误

- 异步任务从事件、生命周期 hook 或具名方法启动；禁止作为 render 的无条件副作用；后台解析 / 计算 / IO 用 background executor 或线程，结果回到对应 context 更新 entity；不应延长已关闭 view 生命周期时 capture 弱 entity，并处理 entity / window 已不存在的情况
- 用 `idle / loading / loaded / failed` 等明确状态表示 async operation；refresh 时尽量保留可用旧数据；防止重复破坏性提交；完成 coherent update 后只 notify 一次
- 结果可能晚于 request / document / view / selection 变化时绑定 revision / ID，拒绝 stale result；错误与弱 Entity 更新失败都必须明确处理；可恢复错误显示在 UI 而不是只写日志；`open_window(...).detach_and_log_err(cx)` 用于窗口打开

### 列表与大数据集

- 数据可能超过小型有界集合时使用虚拟化，并把 virtualization 当 behavior contract：width、typography、rem、row content 变化时 invalidate item measurement
- row identity 与 visible position 分开，禁止每次 render clone 全量数据；stateful list / table 拥有 navigation、selection、scroll coordination、visible range，item renderer 只拥有 row presentation
- 分离 source data 与 domain ID、filtering / sorting、selection、viewport / scroll、row rendering；filter / reorder 后按 domain ID 保持 selection；sorting / filtering 可见且可逆
- 即使多数 element 当前不存在，keyboard selection 与 scroll-to-item 仍必须在 model coordinate 上工作；virtualize 不改变键盘语义
- 选型：一致字段比较用 table，异质内容扫描用 list，真实层级用 tree，只有用户需要安排长期工具或文档时才用 DockArea；不把复杂数据组件当作一种视觉样式

## 界面文案与本地化

### 界面用词

- 让上下文承担上下文：入口只写对象或领域（Users 而非 User Management），不重复界面已表达的信息；受影响范围、不可逆后果、异常前提或恢复方式必须保留；避免“管理”“模块”“页面”“功能”“操作”“系统”等包装词
- 词性：入口与对象用名词，命令用动词（保存、复制、导出），状态用形容词或短语（离线、已是最新版本、待审核）
- 按钮默认简短（一至两词），说明结果而非手势或控件（“保存”“删除”，不用“点击进行保存”）；不提交并离开的操作统一用“取消”；OK 只用于确认已读到纯信息；额外文字只在换来决策所需信息时使用（如“仅从此分组删除” vs “从所有位置删除”）
- 确认对话框是紧凑决策：标题写决策或条件（“删除‘路线图’？”），正文只补充新的作用范围、后果或恢复方式，操作用“取消”+结果词；能说明实际情况时不使用“提示”“警告”“错误”“确认”等泛化标题；避免“您确定要……吗”“是否需要……”“请注意……”以及状态已表达清楚时的“成功”等套话
- 英文 UI 默认 sentence case（专有名词与既定缩写保持原样，仅原生命令菜单等受益于平台惯例时用 title case 且同类控件一致）；标签、按钮、菜单项、tab、标题、占位文字、短状态末尾不加句号，完整说明 / 警告 / 错误句子用完整标点；中文句子用全角标点；日常成功 / 失败消息避免感叹号
- 使用单个省略号字符（`…`）；凡会打开对话框、sheet、独立窗口，或命令完成前还需用户输入 / 选择的按钮与菜单项末尾都加省略号，立即执行的命令不加；进行中任务用不确定进度指示器，不用装饰性点号
- 错误说明发生了什么并给出下一步恢复方式；成功反馈只在结果状态尚不可见时出现
- 全大写只作克制排版强调（极短分组标签、状态、既有缩写或代码），不用于按钮、长标题、完整句子或密集列表，不自动转换所有字符串
- 为重复出现的对象、命令与状态维护产品词表，工具栏、菜单、右键菜单、对话框、快捷键搜索与文档对同一概念用同一个词；先统一意图、层级与术语，再按每种语言自然表达分别写作，不保留源语言语法语序、词数或客套填充；不拼接翻译片段；只有存在 tooltip 等恢复路径时才截断 label；不按一条英文 label 固定控件宽度；A11y 名称与标签可以保持英文，但该例外不适用于可见界面文案

### 本地化

- 单文件多语言格式（rust-i18n v4）：`locales/app.yml`、`locales/update.yml`，顶层 `_version: 2`，语言写在叶子节点（`en`、`zh-CN`、`zh-TW`）
- 声明只在 `crates/remind_me/src/main.rs`：`rust_i18n::i18n!("../../locales", fallback = "en");`；组件语言包通过 `use gpui_kit::component as gpui_component; rust_i18n::extend!(gpui_component);` 合并
- 界面文本一律用 `t!("module.key")`，变量用 `t!("key", version = version)`；新增 key 时**同时**补齐所有语言，不得留空
- key 描述稳定意图（如 `update.title-bar-btn.downloading.text`），不含 screen coordinate，不照抄源语言句子，不用翻译片段拼句子，不因两个含义碰巧有相同英文就复用同一个 key；本地化的是意图而不是 syntax，每个 locale 可独立决定语序、pluralization、标点与所需上下文
- 字符串放回真实组件，在代表性内容、文本扩展、CJK 排版与应用缩放下验证；测试或 lint 覆盖缺失 key、英文资源中的意外 CJK、三个句点组成的省略号、未经设计的 ALL CAPS、固定术语不一致

## 命名与代码风格

### 命名

- 变量名优先取**类型名的小写下划线形式**（`installer_config`、`download_job`、`release_manifest`），类型名无法准确表达用途时才另取（`PathBuf` 类型的安装包叫 `package_path`）
- 命名模式：View / entity 用产品概念（`ProjectList`、`SettingsState`），handler 用 intent（`confirm_delete`、`open_project`）；值类型 control 用名词（`Button`、`Checkbox`、`Tab`）；retained behavior model 用 `<Control>State`（`InputState`、`TableState`）；imperative shared reference 用 `<Control>Handle`；语义通知用 `<Control>Event`；keyboard command 用动词或 intent noun（`Confirm`、`Cancel`、`SelectNext`）；pluggable owner 用 `<Role>Delegate` / `<Role>Provider`；caller 提供的表现用 `render_<part>` / `<part>_renderer`
- 通用 API 命名：fluent property 用名词或形容词（`label`、`disabled`、`selected`、`placement`）；通用非布尔 builder 用 `with_<field>`（`with_size`、`with_mode`）；原地修改用 `set_<field>`（`set_items`、`set_selected_index`）；新 API 中消费并返回 `Self` 的链式构造方法**不加** `set_`（已公开的链式 `set_position` 等仅作兼容例外，不得作为新 API 范例）；Boolean reader 用 `is_<adjective>` / `has_<noun>`（值持有某物用 `has_`，状态或许可用 `is_`，优先形容词形式如 `is_closable` 而非 `can_close`，禁止新增 `can_` reader）；Boolean builder 用 `disabled(bool)`、reader 用 `is_disabled()`；含 non-boolean field 的公开接口用 `with_item_ix(...)` 构造、`item_ix()` 读取
- 回调用 `on_<event/intent>`：只有真正 click-level 契约才用 `on_click`，controlled semantic primitive 优先 `on_change(next_value, ...)`，model-driven change 不伪造 `ClickEvent`；lifecycle hook 用 `on_will_change`（可 veto / prepare）、`on_change`（观察请求或当前值）、`on_confirm`（提交选择）、`on_dismiss`（关闭 transient surface）；文档说明 callback 发生在 internal state change 之前、之后还是代替它，以及是否可同步 re-enter
- 渲染区域用 `render_<region>`；零基索引用 `_ix`（禁止再引入 `_idx`，已公开的 `selected_index` 等保持兼容）；identifier 后缀 `Id`；collection 用有意义复数；同一 subsystem 不混用 `idx` / `index` / `ix`；只有真正擦除 type boundary 的 wrapper 才加 `Any`（如 `AnyInputState`、`AnyElement`）；predicate 尽量正向命名，但已建立的 control semantic（如 `disabled`）保持一致
- 名字在某个东西内部被读时不重复外层已说过的话（`with_item_ix(ix)` 而非 `with_item_ix(item_ix)`）；同一类型的字段保持相同缩写程度，builder 字段与 `with_` 命名始终配对；只有外层名字确实能消除歧义时才缩短，短形式在生态别处同时是另一量的既有术语时在 doc comment 说明所指
- 精确区分领域词：`selected`（持久 membership / active item）/ `focused`（keyboard target）/ `hovered`（pointer presence）/ `confirmed`（activation result）；`open` / `close`（overlay / disclosure state）/ `show` / `hide`（transient presentation request）/ `expand` / `collapse`（结构）；`disabled`（禁止交互）/ `readonly`（允许导航选择但禁止编辑，一律拼作一个词，不写 `read-only` 或 `read only`）/ `loading`（操作中并应防止重复提交）；`index`（当前位置）/ `id`（稳定 identity）/ `IndexPath`（层级位置），禁止重排数据用 index 持久化或作 key；`value`（controlled domain data）/ `presentation`（render 用 read-only snapshot）/ `state`（retained behavior）；`placement`（side / anchor policy）/ `position`（resolved geometry）；`size`（semantic control tier）/ `width` / `height` / `bounds`（geometry）；named slot（`header`、`footer`、`trigger`、`content`）具有额外语义
- 禁止模糊 public name：`data`、`item2`、`handle_action`、`update_ui`、`process`、`manager`、`config`；只有确实协调集合或生命周期时才用 `Manager`（如 `ToastManager`）
- 命名新 method 前先搜索 GPUI、`gpui-base` 与 GPUI Component；生态无既有词时参考 macOS / Windows control 术语；同一概念在所有组件中使用同一个词；不使用偶然的 web-framework 词汇
- Rust type / Action 用 `UpperCamelCase`；module / function / method / field / local 用 `snake_case`；constant 用 `SCREAMING_SNAKE_CASE`

### 公共 API 与文档

- 构造函数建立合法 default；builder 消费并返回 `Self` 并使用 domain 词汇；需要持续演进的行为接口使用私有字段、构造方法与读取方法；内部重组时保持 public module path（稳定 module seam 与明确 re-export）
- 含公开字段的 pub struct（含配置、主题令牌、几何数据、序列化结构）一律加 `#[non_exhaustive]` 并提供构造函数、`Default` 或 builder；调用方从不构造的快照不必为对称发布构造方法
- 公开文档先说明 type 做什么、谁拥有 state；记录 default、platform limitation、focus behavior、callback ordering 以及何时需要 notify、emit 或 theme sync；example 使用当前可编译 API 与稳定 ID
- 构造函数（含预设构造函数）的文档注释必须写明构造后的字段取值，多个构造函数默认值不同时逐个列清
- 注释用中文，记录 invariant、为什么和意外生命周期约束，不复述显而易见的 builder；**注释结尾不加句号**，不用口语化表达；函数注释写清用了哪些入参、做什么、返回什么
- 链式配置统一用 `bon`（`#[derive(Clone, bon::Builder)]`、`#[builder(default = ...)]`、`bon::vec![]`），不手写 `with_*` 构造函数
- 错误类型用 `#[derive(Debug, thiserror::Error)]` + `#[non_exhaustive]`，文档中文、`#[error("...")]` 英文文案
- 导入分三组：`std` → 外部 crate → `crate::`；使用 edition 2024 语法（`let` chains 等）
- 使用 `rustfmt` 并满足 workspace Clippy，不使用宽泛 `allow` 掩盖无关 warning

### 测试

- 单元测试内联在同文件 `#[cfg(test)] mod tests`；测试分层：纯逻辑测试（state transition、geometry、parsing、ordering）、GPUI context 测试（entity、event、subscription）、`VisualTestContext` 交互测试（focus、keyboard、pointer、layout、rendered state）、应用 smoke test（完整 workflow），选择能证明行为的最低层
- 交互组件测试 semantic contract 而非 implementation detail：pointer / keyboard 激活、controlled value change、disabled、focus movement、event count / order、stable ID、关键 empty / failure state
- Bug 可稳定复现时修复前先加 regression test
- 依赖真实 window system 的 UI 行为通过 accessibility tree 的 role、label、value、enabled、focus、selection 验证，每次改变 state 后重新读取 tree（element index 只是 snapshot）；screenshot 只验证 semantic tree 无法表达的视觉事实，coordinate input 是最后手段
- automated 与 manual evidence 分开报告；“能编译”不是 UI quality bar

## 项目专属约束

- 更新流程：仅启动时自动检查；下载与安装必须由用户显式触发，不允许下载完成后自动安装或自动退出；安装编排只走 `auto_update_helper`，`InstallerConfig` 参数以 `--` 分隔助手参数与安装包参数
- 版本唯一来源是 `crates/remind_me/Cargo.toml`；打包、签名与 `version/version.json` 由 `script/bundle-windows.ps1` 生成，release 构建用 `strip = "symbols"`、`panic = "abort"`，Windows release 用 `windows_subsystem = "windows"` 隐藏控制台
- 系统语言探测用 `utils::locale::detect_locale`，可用语言来自 `rust_i18n::available_locales!()`
- 平台能力边界：不假设 native 与 web target 支持相同能力（window decoration、accessibility bridge、system notification、clipboard、scroll gesture、font、timing 等）；platform-specific 代码放在窄 capability seam 后并定义 fallback，platform branch 即使 presentation 不同也保留 semantic contract

## 编码前与验证

- 修改前先读最近的实现、对应测试、re-export seam 与相关组件文档；在当前源码或文档中搜索方法签名，不从 React / CSS / 旧 GPUI 示例类比翻译，不发明 GPUI 方法
- 关键依赖方法以 `gpui-kit` 当前版本为准；`gpui-fast` 与上游后端混用问题见根 `Cargo.toml` 注释
- 每次改动确认 6 个问题：behavior owner 与 presentation owner 是谁；retained identity 与 state lifecycle 是什么；pointer / keyboard / focus / accessibility contract 是什么；layout 与 overflow owner 是谁；使用哪些 theme token 及例外为何存在；哪个 test 会在行为退化时失败
- 实现检查表：state 与 side-effect ownership 明确；`RenderOnce` / `Entity<T>` 有意选择；repeated element 使用稳定域 ID；theme token 与 component `Size` 替代孤立 visual literal；keyboard Action、focus、disabled 与 overlay 共同工作；loading、empty、error、cancellation path 存在；长数据使用适当 virtualized component；public API 保持 dependency direction 与 encapsulation；test 在适当层证明 behavior；formatting、Clippy、targeted test 与相关 example 通过
- 性能：render 中不无条件 mutate 或 notify；不每帧重建 Entity、Subscription、FocusHandle 与昂贵 data structure；coherent state change 后只 notify 最窄 owner；长 collection virtualize 只 render visible range；不为满足 closure clone 大 string / collection，capture stable handle / shared data；先 measure 再 cache，cache 有明确 invalidation owner；animation work 有界并遵守 reduced motion
- 常见失败模式（必须避免）：一个 Entity 保存整个应用互不相关的 state；长 render 中混入 business logic 或 network request；reorderable content 使用 random / index ElementId；literal color / radius 破坏 custom theme；已有 semantic component 时仍用 clickable div 重做 focus / keyboard / disabled / a11y；duplicated local state 与 controlled model 漂移；render mutation 引发 `cx.notify()` loop；没有 owner 的 nested scroll；为 one-off screen 新增 component variant；可逆低风险操作也弹 confirmation dialog；test 只调用 internal method 从不执行 pointer / keyboard 行为
- 不以大范围重构替代对仓库架构的匹配
- 提交前运行：

```text
cargo fmt --all
cargo clippy --workspace --all-targets
cargo test -p auto_update -p utils
cargo check -p remind_me
```
