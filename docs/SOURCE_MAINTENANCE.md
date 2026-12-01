# Source maintenance boundary / 后续源码维护边界

2026-12-02 决策人定：交付物只有两个 DLL（含 C 头文件、Python/C# 绑定与校验清单），Rust 源码公开仅供参考、不建议直接使用。下游过渡方式是把所用发布版的源码复制进自己仓库自行维护——复制后的副本归下游维护，本仓只维护发布版源码，不替副本修复。下文「Git 源码依赖 + 宿主显式升级固定版本」是 2026-10-27 起的接入方式记录，只对仍按该方式接入的下游适用。

The delivered form is the two DLLs with headers, bindings and checksums (2026-12-02 decision); the Rust sources are published for reference only. During the transition a downstream team copies the release source it uses into its own repository and maintains that copy itself. The Git-dependency handoff described below applies only while a downstream still consumes that way.

FrameBraid is the sole maintenance source for Media/Vision SDK code. AM-RT's
original decoupling is merged. Its authorized 2026-10-27 intermediate integration
consumes source commit `9ecd93307fc46947cf1aa70be165077e1cd1f072` through
Cargo Git dependencies. The source commit is available on GitHub main; it is
not a new tag or Release. Published v0.1.0 remains unchanged.
The host no longer carries seven editable core crates. The host statically links
SDK code; DLL delivery is a separate form, not a second host runtime.

FrameBraid 为 SDK 唯一维护源。AM-RT 的源头解耦已合入，本轮已按授权切换为固定
Git 源码依赖并移除七份核心副本；业务 DTO、凭据持久化和任务适配仍在宿主。
按此方式接入期间，SDK 未发布的本地改动不会自动进入宿主，不在两仓分别修核心。

While a downstream consumes a pinned Git source revision, core fixes are
reviewed/tested here and a host upgrade explicitly changes complete revisions and
lockfiles, verifies source identity/builds/affected behavior, and is committed
independently. Existing releases and extraction records are not
rewritten. No automatic source synchronization, upload or DLL replacement is implied.

版本升级与目录说明见 [Local layout / 两仓维护](LOCAL_LAYOUT.md)。本轮只本地提交，
不推送、不打标签、不发布；原始来源记录与历史交付证据保留。

## Reviewed local source revisions / 已评审源码修订

`sdk-source-manifest.json` remains the original extraction record. The optional
`sdk-source-revisions.json` binds that exact file's SHA-256 and a review-base commit,
then records each authorized replacement/addition with its previous/current digest and reason.
The checker verifies unchanged files against the original and revised files against the overlay;
unregistered drift still fails. Git history records the review and subsequent implementation commit.

原始清单保留原字节；修订文件必须有前后摘要和原因，新增文件以前摘要 null 明确登记。
修订不是自动信任机制，也不是正式发布记录；须人工审查差异，不能以覆盖指纹代替验证。
