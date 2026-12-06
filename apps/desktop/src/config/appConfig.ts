// 应用配置入口：类型、默认值与读写分别放在同目录模块。

export * from "./types";
export { defaultConfig } from "./defaults";
export {
  getConfig,
  updateConfig,
  replaceConfig,
  resetConfig,
  reloadConfig,
  subscribeConfig,
  type ConfigPatch
} from "./storage";
