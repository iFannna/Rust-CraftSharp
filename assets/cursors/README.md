# 内置光标素材

本目录不参与前端构建，由 `src-tauri/build.rs` 在编译期整体嵌入，供设置页「光标」分区使用。

## 目录约定

```
assets/cursors/<pack-id>/
  manifest.json        可选，缺省时按文件名推测角色
  arrow.cur            角色文件，.cur 或 .ani
  hand.cur
  ...
```

`manifest.json`：

```json
{
  "name": "显示名称",
  "roles": {
    "arrow": "arrow.cur",
    "hand": "hand.cur"
  }
}
```

`roles` 的键可以是内部角色 id（`arrow`、`hand`、`wait` 等），也可以是注册表值名（`Arrow`、`Hand`、`Wait` 等）。
没有 manifest 时按文件名匹配角色，例如 `Normal Select.cur`、`Working in Background.ani`、`Link Select.cur`。

## 许可

只收许可允许随应用再分发的素材，来源页面与许可原文记录在每个包目录的 `README.md`（不会被打包进二进制）。

## 从制作器导出

设置页「光标」里的「自定义光标」可以直接制作并导出 zip，解开后把 `manifest.json` 与各角色 `.cur/.ani` 放进 `assets/cursors/<pack-id>/` 即可成为内置包。
