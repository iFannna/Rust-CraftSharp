# Minecraft 资源参考库

本目录不参与构建，只作为新增 MC 原版实体时的权威参考。应用实际使用的模型、动画与贴图在 `assets/` 下，路径均相对仓库根目录。

## 内容与来源

- `reference/bedrock/entity/*.geo.json`、`reference/bedrock/*.animation.json`：Mojang 官方基岩版资源包，取自 Mojang/bedrock-samples 的 main 分支，用于数据驱动几何对照与官方动画角度。少部分动画 JSON 带注释，属原样数据。
- `reference/java/net/minecraft/**`：Java 版反编译源码（Mojang 映射），取自 MCFireworkDev/MinecraftDeobfuscated-Mojang 的 snapshot 分支，是模型结构、逐面 UV 与姿态常数的权威来源。该公开仓库只到 2023 年，26.3 的源码需用 Bram1903/MinecraftSourcesGenerator 本地生成，生成结果不入库。
- `assets/minecraft/textures/`：从 26.3 客户端 jar 原样解包，路径与 jar 内一致。
- `assets/minecraft/sounds/`：26.3 客户端音频资源，路径与 jar 内一致；只收录实体预览用到的事件引用的文件。
- `reference/minecraft-26.3/sounds.json`：26.3 客户端 `sounds.json` 原样导出，实体音频事件、随机权重与事件间引用均以此为准。
- `assets/minecraft/textures/{item,block}/data/categories.json`：按 26.3 `CreativeModeTabs` 的官方创造栏重建，物品与方块分类不再手写。

## 新增一个实体

- `reference/minecraft-26.3/layers.json`：26.3 客户端模型层的精确导出。26.1 起官方 jar 不再混淆，用本地 JDK 25 运行游戏自己的 `LayerDefinitions.createRoots()` 并反射读取骨骼与立方体（含 UV、mirror、inflate、texScale、PartPose scale）。该导出工具属于本地临时工具，不入库。
- `apps/desktop/scripts/build-entity-models.mjs`：读取上面的导出与 `apps/desktop/src/entity3d/entities.json` 注册表，生成 `assets/minecraft/models/entity/*.json`。新增实体时在注册表登记 id、分组、变体、模型层与贴图即可，不再手工转录 `addBox`。`LayerDefinition` 根节点上的 `MeshTransformer.scaling`（如恶魂 4.5、村民 0.9375）会烘焙到顶层骨骼的枢轴与缩放里；投掷物、船、矿车、软垫等渲染器自带的垂直偏移由脚本内 `MODEL_SHIFT` 一并烘焙。
- 动画：用同一套反射方式让模型类执行 `setupAnim`，按待机/行走/奔跑/攻击等状态采样后写入 `assets/minecraft/animations/<实体>/`。烘焙工具同样留在本地，不入库。
- `reference/minecraft-26.3/hitboxes.json`：26.3 实体碰撞箱的精确导出。反射读取 `BuiltInRegistries.ENTITY_TYPE` 的 `width / height / eyeHeight` 与 `living`（工厂构造栈判定），并反射 `Avatar.POSES` 得到玩家各姿态尺寸。
- `apps/desktop/scripts/build-entity-hitboxes.mjs`：按注册表生成 `apps/desktop/src/entity3d/hitboxes.json`，还原幼年 0.5、史莱姆体型、硫磺立方体大小、河豚膨胀、画变体尺寸、物品展示框与末影龙分体等特殊规则。
- `apps/desktop/scripts/build-entity-sounds.mjs`：读取 `sounds.json` 与实体注册表，生成 `apps/desktop/src/entity3d/sounds.json`。实体 id 与原版声音分组不一致的（村民、船、矿车等）在脚本内映射；变体与幼年（猫、鸡、马、鹦鹉螺、猪、狼）切到对应声音组；猫、鸡、牛、猪、狼出生时随机分配的声音变体（classic/moody 等）全部生成，预览用「声线」下拉切换；事件引用会递归展开成文件条目，并统一生成中文标签。音频文件路径指向 `assets/minecraft/sounds/`，脚本会检查缺失文件。
- 贴图路径以 26.3 客户端 jar 内路径为准；变体（牛/猪/鸡气候变体、马/猫/狼花色、幼年等）在注册表 variants 中登记。
- 旧的 `build-models.mjs` / `build-animations.mjs` 是 1.20 时代的手工转录，仅作历史参考，不再用于新增实体。

## 方块与物品模型

- `assets/minecraft/models/{block,item}`：26.3 客户端 jar 原样解包的方块与物品模型 JSON；`assets/minecraft/items` 是物品到模型的注册表。
- `assets/minecraft/textures/{block,item,painting}` 与 `assets/minecraft/data/painting_variant`：方块/物品/画贴图与画变体数据。
- 运行时 `entity3d/blockModel.ts` 解析父级继承、纹理变量、面 UV、元素旋转与显示变换，供掉落物、掉落方块、TNT、画、投掷物和展示实体使用；注册表里用 `block` / `item` / `painting` / `sprite` 字段引用。

## 坐标约定

Java 模型空间是 y 向下、正面朝 -z。烘焙时绕 X 轴转 180°：x 不变，y、z 取反，骨骼旋转角 (x,-y,-z)。项目内正面为 +z，贴图按官方逐面顶点表映射，不做手工翻转。

## 许可

以上内容版权归 Mojang，仅用于本项目的 Minecraft 相关开发参考，使用时遵守 Minecraft 最终用户许可协议。
