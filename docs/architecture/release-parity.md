# 发布对齐检查

Foldo 的稳定版默认由 GitHub Actions 发布。如果只有上一稳定版已登记的能力契约或 UI 迁移问题阻断自动发布，可以按下文的手动流程发布。两条路径都要检查平台对齐、测试结果和发布包。

## PR 检查

[`platform-parity.yml`](../../.github/workflows/platform-parity.yml) 检查每个 PR。

1. 修改 Windows 前端或系统集成时添加 `platform:windows`。修改 `Cargo.toml` 也按 Windows 前端改动处理。
2. 修改 macOS 源码时添加 `platform:macos`。
3. Windows UI 有变化而 macOS 源码没有变化时，添加 `parity:required`，跟踪对齐评审或后续实现。
4. README 功能矩阵必须记录 Windows 和 macOS 的支持情况。能力契约矩阵还必须包含能力 ID、CLI、MCP、两端 UI 和迁移状态。
5. 每个 UI 边界指纹必须匹配唯一的例外规则。待迁移的业务调用必须登记为发布阻断项。

## 两条发布路径的共同要求

- 把候选提交与上一稳定版标签比较，检查 Windows 和 macOS 的功能对齐。若只有 Windows UI 变化，在发布说明中说明平台专用的原因，并单独写一行 `macOS parity: not required`。此标记只适用于源码对齐检查。
- 在 `docs/RELEASE_NOTES_<版本标签>.md` 中分别用 `- Windows:` 和 `- macOS:` 列出安装入口。
- 确认没有未关闭的 `parity:required` PR。常规隐私检查、功能矩阵检查、UI 边界检查和发布对齐检查均须通过。
- 发布包须对应同一版本和同一份应用源码。先在草稿中检查平台、版本、文件名和内容，再逐项比对上传文件的大小和 SHA-256。公开后确认 Latest 指向目标标签，并验证下载和更新入口。

在仓库根目录运行以下检查。以下命令从 Cargo.toml 读取稳定版版本号，使用已登录的 GitHub CLI 查询 PR。

```bash
TAG="v$(awk -F'"' '/^version = / { print $2; exit }' Cargo.toml)"
python3 .github/scripts/check-privacy.py
bash .github/scripts/check-feature-matrix.sh
python3 .github/scripts/check-ui-boundary.py
bash .github/scripts/check-release-parity.sh "$TAG"
gh pr list --state open --label parity:required
```

## 自动发布

[`release.yml`](../../.github/workflows/release.yml) 和 [`release-parity.yml`](../../.github/workflows/release-parity.yml) 保留严格的稳定版检查。能力契约和 UI 边界的发布阻断项必须清零。Linux 检查、发布性能检查、Windows 完整 GPUI 测试和构建、macOS 完整验证和构建全部通过后，工作流才会发布。

PR 的性能和启动检查提供对比、警告和产物审计。发布性能工作流使用同一策略，并通过 `--fail-on-regression` 阻止性能回退。

## 已知迁移问题的手动发布

从 v0.6.113 起，维护者已明确要求发布稳定版时，可以沿用已登记的历史例外。符合以下条件时，无需为同一批遗留问题逐版重复申请批准。

1. 分别运行下面两条严格检查，记录各自的结果。与上一稳定版的 README 能力契约、`ui-boundary-baseline.json` 和 `ui-boundary-exceptions.json` 比对具体条目、调用次数和归属问题。只允许延续或减少已登记的阻断项，不能只比较总数。
2. 本次改动的功能测试和回归检查通过。Windows 与 macOS 均完成打包和验证。涉及安装器时，检查安装、覆盖安装、开始菜单入口和卸载清理。
3. 在发布说明中注明沿用的历史问题和本次验证范围。保留原始检查结果，按共同要求核验草稿，再手动将稳定版设为 Latest。

```bash
bash .github/scripts/check-feature-matrix.sh --release-readiness
python3 .github/scripts/check-ui-boundary.py --release-readiness --check-open-parity-prs --repo "$(gh repo view --json nameWithOwner --jq .nameWithOwner)"
```

如发现新增阻断项、未完成的平台对齐、测试失败、已知性能回退、构建或校验异常，应保留草稿并处理问题。手动发布不修改自动检查和既有基线。

首次沿用的基准为 v0.6.112 的 7 项能力契约和 113 个 UI 业务调用指纹。这些数字仅作历史记录。已解决的问题不得重新计入例外。
