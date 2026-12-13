/**
 * Client half of the portfolio bundle.
 *
 * Two native DSH Web surfaces, no bottom bar and no overlay:
 * - a `sidebar.panellist` entry labelled 船长, and
 * - a root-scoped `main` keyed page that answers "what should move forward now".
 *
 * The page reads snapshots from the bundle's Host route, which shells out to the
 * local `cs` CLI. R3 cards require an explicit second confirmation; nothing is
 * ever executed. Polling stops whenever the panel is not selected or the page is
 * hidden.
 */

window.__ModuleLoader__.load({
  id: '@local/portfolio',
  factory(require) {
    const React = require('react')
    const h = React.createElement

    /** Locale namespace owned by this bundle. */
    const NS = 'portfolio'
    /** The main-panel id shared by the sidebar entry and the page. */
    const PANEL_ID = 'portfolio'
    /** Shared authenticated RPC channel and this bundle's endpoint on it. */
    const CHANNEL = '/api'
    const ENDPOINT = 'portfolio'
    /** Snapshot refresh cadence while the panel is visible. */
    const POLL_MS = 30_000
    /** The Host bounds each `cs` call to 10 s; leave room for three in parallel. */
    const REQUEST_TIMEOUT_MS = 20_000

    const EN = {
      panel: 'Captain',
      eyebrow: 'Captain',
      pageTitle: 'What should move forward now',
      refreshedAt: 'Updated {time}',
      refresh: 'Refresh',
      retry: 'Retry',
      loading: 'Loading…',
      connectionFailed: 'Connection failed',
      errorSummary: 'The portfolio CLI did not answer: {message}',
      tabsLabel: 'Portfolio views',
      tabBatch: 'Current batch ({count})',
      tabOpen: 'All pending ({count})',
      tabHistory: 'History',
      statPending: 'Pending',
      statDecided: 'Decided',
      statDue: 'Due',
      statBatch: 'Current batch',
      emptyBatch: 'No cards in the current batch.',
      emptyOpen: 'No pending decisions; the queue is empty.',
      emptyHistory: 'No decided cards yet.',
      batchUnavailable: 'The current batch could not be read: {message}',
      openUnavailable: 'Pending decisions could not be read: {message}',
      historyUnavailable: 'History could not be read: {message}',
      back: 'Back to list',
      recommendation: 'Recommended: {option} · {confidence}%',
      recommendationPlain: 'Recommended: {option}',
      deadline: 'Due {time}',
      deferredUntil: 'Deferred to {time}',
      noDeadline: 'No deadline',
      defer: 'Defer',
      deferring: 'Deferring…',
      deferReason: 'Deferred from the plugin',
      r3Title: 'R3 needs confirmation',
      r3Body: 'It is recorded immediately after you confirm. Nothing is executed automatically.',
      confirm: 'Confirm',
      cancel: 'Cancel',
      currentBadge: 'Current batch',
      classGeneral: 'General',
      classLocalCode: 'Local code',
      classTestsDocs: 'Tests & docs',
      classDepPatch: 'Dependency patch',
      classDevConfig: 'Dev config',
      classArchitecture: 'Architecture',
      classSchema: 'Data model',
      classExternal: 'External',
      classProduction: 'Production',
      statusOpen: 'Open',
      statusDeferred: 'Deferred',
      statusDecided: 'Decided',
      statusExpired: 'Expired',
      statusCancelled: 'Cancelled',
      statusUnknown: 'Unknown',
      outcome: 'Outcome',
      outcomeSuccess: 'Success',
      outcomeFailure: 'Failure',
      outcomePartial: 'Partial',
      outcomeReverted: 'Reverted',
      noOutcome: 'No outcome recorded',
      evidence: 'Evidence',
      noEvidence: 'No evidence recorded',
      artifacts: 'References',
      noArtifacts: 'No task, PR or commit recorded',
      task: 'Task',
      pr: 'PR',
      commit: 'Commit',
      links: 'Links',
      decidedAt: 'Decided {time}',
      updatedAt: 'Updated {time}',
      openDetail: 'Open card',
      requestFailed: 'Request failed: {message}',
      notFound: 'That card left the pending queue; the list was refreshed.',
      r3Required: 'This R3 card still needs the second confirmation.',
      unknownError: 'unknown error',
      help: 'Decisions are recorded only; nothing is executed automatically.',
      attentionTitle: 'Sessions waiting for you',
      attentionLoading: 'Checking sessions…',
      attentionEmpty: 'No session is waiting for your input.',
      attentionError: 'Could not read DSH session state',
      attentionUnregistered: 'Unregistered project',
      attentionOpen: 'Open session',
      attentionUntitled: 'Untitled session',
      attentionApproval: 'Approval',
      attentionQuestion: 'Question',
      attentionOther: 'Input',
      tabCustody: 'Custody ({count})',
      custodyTitle: 'Session custody',
      custodyHint: 'Attach a DSH session. L1 only reminds you; L2 answers low-risk questions automatically. Approvals always wait for you. IDs not starting with session- are Claude Code sessions; their L2 answers low-risk questions.',
      custodySession: 'Session ID',
      custodyAutonomy: 'Autonomy',
      custodyAttach: 'Attach',
      custodyAttaching: 'Attaching…',
      custodyRelease: 'Release',
      custodyReleasing: 'Releasing…',
      custodyEmpty: 'No sessions are custodied yet.',
      custodyL1: 'L1 observe',
      custodyL2: 'L2 low-risk',
      custodyProject: 'Project',
      custodyUnregistered: 'Unregistered project',
      custodyAttached: 'Custodied',
      custodyNotify: 'Notify',
      custodyLog: 'Recent captain actions',
      custodyNoLog: 'No actions yet.',
      custodyAttachFailed: 'Attach failed: {message}',
      custodyReleaseFailed: 'Release failed: {message}',
      custodyUpdateFailed: 'Policy update failed: {message}',
      custodyActionAnswered: 'Answered',
      custodyActionEscalated: 'Escalated',
      custodyActionAllowed: 'Allowed once',
      custodyActionError: 'Error',
      custodyQuestion: 'Question',
      custodyApproval: 'Approval',
      tabClaude: 'Claude Code ({count})',
      claudeTitle: 'Claude Code waiting',
      claudeHint: 'L1 is read-only. L2 answers low-risk questions and only explicitly allowlisted permissions. The Captain never writes arbitrary content into a Claude Code session.',
      claudeEmpty: 'No Claude Code session is waiting.',
      claudeError: 'Could not read Claude Code events: {message}',
      claudeQuestion: 'Question',
      claudePlan: 'Plan approval',
      claudePermission: 'Permission',
      claudeNotification: 'Notification',
      claudeAttach: 'Attach (read-only)',
      claudeAttached: 'Read-only',
      claudeOptions: 'Options: {options}',
      custodySource: 'Source',
      custodySourceClaude: 'Claude Code',
      custodyReadOnly: 'Read-only',
      claudeL1: 'Read-only',
      claudeL2: 'Answer low-risk',
      claudeWritebackHint: 'L1 read-only. L2 answers low-risk questions; permission auto-allow only for an explicit tool allowlist.',
    }

    const ZH = {
      panel: '船长',
      eyebrow: '船长',
      pageTitle: '现在该推进什么',
      refreshedAt: '最近刷新 {time}',
      refresh: '刷新',
      retry: '重试',
      loading: '载入中…',
      connectionFailed: '连接失败',
      errorSummary: 'portfolio CLI 没有响应：{message}',
      tabsLabel: '组合视图',
      tabBatch: '当前批 ({count})',
      tabOpen: '全部待决策 ({count})',
      tabHistory: '历史',
      statPending: '待决策',
      statDecided: '已决策',
      statDue: '到期',
      statBatch: '当前批',
      emptyBatch: '当前批没有卡片。',
      emptyOpen: '没有待决策；队列是空的。',
      emptyHistory: '还没有历史决策。',
      batchUnavailable: '当前批读取失败：{message}',
      openUnavailable: '待决策读取失败：{message}',
      historyUnavailable: '历史读取失败：{message}',
      back: '返回列表',
      recommendation: '推荐：{option} · 置信度 {confidence}%',
      recommendationPlain: '推荐：{option}',
      deadline: '截止 {time}',
      deferredUntil: '延期至 {time}',
      noDeadline: '无截止时间',
      defer: '延期',
      deferring: '延期…',
      deferReason: '插件延期',
      r3Title: 'R3 需确认',
      r3Body: '确认后立即记录；不会自动执行。',
      confirm: '确认',
      cancel: '取消',
      currentBadge: '当前批',
      classGeneral: '综合',
      classLocalCode: '本地代码',
      classTestsDocs: '测试文档',
      classDepPatch: '依赖补丁',
      classDevConfig: '开发配置',
      classArchitecture: '架构',
      classSchema: '数据模型',
      classExternal: '对外',
      classProduction: '生产',
      statusOpen: '待决策',
      statusDeferred: '已延期',
      statusDecided: '已拍板',
      statusExpired: '已过期',
      statusCancelled: '已取消',
      statusUnknown: '未知状态',
      outcome: '结果',
      outcomeSuccess: '成功',
      outcomeFailure: '失败',
      outcomePartial: '部分完成',
      outcomeReverted: '已回滚',
      noOutcome: '无结果记录',
      evidence: '证据',
      noEvidence: '无证据记录',
      artifacts: '关联',
      noArtifacts: '无 task / PR / commit',
      task: '任务',
      pr: 'PR',
      commit: '提交',
      links: '链接',
      decidedAt: '拍板于 {time}',
      updatedAt: '更新于 {time}',
      openDetail: '打开卡片',
      requestFailed: '操作失败：{message}',
      notFound: '这张卡已不在待决策中，列表已刷新。',
      r3Required: '这张 R3 卡仍需要二次确认。',
      unknownError: '未知错误',
      help: '只记录决策，不会自动执行。',
      attentionTitle: '需要你处理的会话',
      attentionLoading: '正在检查会话…',
      attentionEmpty: '没有等待你输入的会话。',
      attentionError: '无法读取 DSH 会话状态',
      attentionUnregistered: '未注册项目',
      attentionOpen: '打开会话',
      attentionUntitled: '未命名会话',
      attentionApproval: '审批',
      attentionQuestion: '回答',
      attentionOther: '输入',
      tabCustody: '托管 ({count})',
      custodyTitle: '会话托管',
      custodyHint: '把 DSH 会话交给船长。L1 只提醒；L2 自动回答低风险问题；审批始终等你。不以 session- 开头的 id 是 Claude Code 会话，L2 时代答低风险问题。',
      custodySession: '会话 ID',
      custodyAutonomy: '授权',
      custodyAttach: '托管',
      custodyAttaching: '托管中…',
      custodyRelease: '解除',
      custodyReleasing: '解除中…',
      custodyEmpty: '还没有托管中的会话。',
      custodyL1: 'L1 观察',
      custodyL2: 'L2 低风险',
      custodyProject: '项目',
      custodyUnregistered: '未注册项目',
      custodyAttached: '托管中',
      custodyNotify: '通知',
      custodyLog: '最近托管动作',
      custodyNoLog: '还没有动作。',
      custodyAttachFailed: '托管失败：{message}',
      custodyReleaseFailed: '解除失败：{message}',
      custodyUpdateFailed: '更新授权失败：{message}',
      custodyActionAnswered: '已回答',
      custodyActionEscalated: '已升级',
      custodyActionAllowed: '已批准一次',
      custodyActionError: '错误',
      custodyQuestion: '提问',
      custodyApproval: '审批',
      tabClaude: 'Claude Code ({count})',
      claudeTitle: 'Claude Code 等待',
      claudeHint: 'L1 只读；L2 代答低风险问题，权限仅限显式 allowlist。船长不会向 Claude Code 会话写入任意内容。',
      claudeEmpty: '没有等待中的 Claude Code 会话。',
      claudeError: '读取 Claude Code 事件失败：{message}',
      claudeQuestion: '提问',
      claudePlan: '计划审批',
      claudePermission: '权限',
      claudeNotification: '通知',
      claudeAttach: '托管（只读）',
      claudeAttached: '只读',
      claudeOptions: '选项：{options}',
      custodySource: '来源',
      custodySourceClaude: 'Claude Code',
      custodyReadOnly: '只读',
      claudeL1: '只读',
      claudeL2: '代答低风险',
      claudeWritebackHint: 'L1 只读；L2 代答低风险问题，权限仅限显式 allowlist。',
    }

    // DSH-native page styling: alias tokens, inherited font, shallow fills and
    // no shadow/panel chrome. The inner column matches the Plugins page rhythm.
    const STYLES = [
      '.dsh-portfolio-page{height:100%;min-height:0;overflow-y:auto;overflow-x:hidden;background:var(--dsw-alias-bg-base);color:var(--dsw-alias-label-primary);font-family:var(--dsw-font-family);font-size:13px;line-height:20px;box-sizing:border-box}',
      '.dsh-portfolio-page *{box-sizing:border-box}',
      '.dsh-portfolio-page :focus-visible{outline:2px solid var(--dsw-alias-border-selected);outline-offset:2px}',
      '.dsh-portfolio-inner{max-width:960px;margin:0 auto;padding:calc(28px + var(--dsh-frame-top-clearance,0px)) clamp(24px,4vw,48px) 48px}',
      '.dsh-portfolio-head{display:flex;align-items:flex-start;gap:16px;margin:0 0 18px;min-width:0}',
      '.dsh-portfolio-head-main{min-width:0;flex:1}',
      '.dsh-portfolio-eyebrow{margin:0;color:var(--dsw-alias-label-tertiary);font-size:12px;line-height:16px;letter-spacing:.04em;text-transform:uppercase}',
      '.dsh-portfolio-title{margin:2px 0 0;color:var(--dsw-alias-label-primary);font-size:20px;font-weight:500;line-height:28px}',
      '.dsh-portfolio-sub{margin:4px 0 0;color:var(--dsw-alias-label-tertiary);font-size:12px;line-height:18px}',
      '.dsh-portfolio-head-actions{flex:none;display:flex;align-items:center;gap:6px;padding-top:6px}',
      '.dsh-portfolio-btn{display:inline-flex;align-items:center;justify-content:center;gap:4px;height:32px;padding:0 12px;border:0;border-radius:16px;background:transparent;color:var(--dsw-alias-label-primary);font:inherit;font-size:13px;line-height:20px;cursor:pointer}',
      '.dsh-portfolio-btn:hover:not(:disabled){background:var(--dsw-alias-interactive-bg-hover)}',
      '.dsh-portfolio-btn:disabled{opacity:.5;cursor:default}',
      '.dsh-portfolio-btn-outline{box-shadow:inset 0 0 0 1px var(--dsw-alias-border-l4)}',
      '.dsh-portfolio-btn-warn{color:var(--dsw-alias-state-warn-label)}',
      '.dsh-portfolio-stats{display:grid;grid-template-columns:repeat(4,minmax(0,1fr));gap:10px;margin:0 0 20px}',
      '.dsh-portfolio-stat{min-width:0;padding:12px 14px;border-radius:var(--dsw-radius-md);background:var(--dsw-alias-card-fill,var(--dsw-alias-bg-layer-1))}',
      '.dsh-portfolio-stat-label{color:var(--dsw-alias-label-tertiary);font-size:12px;line-height:16px}',
      '.dsh-portfolio-stat-value{margin-top:2px;color:var(--dsw-alias-label-primary);font-size:22px;font-weight:600;line-height:28px;font-variant-numeric:tabular-nums}',
      '.dsh-portfolio-attention{margin:0 0 18px;padding:14px 16px;border-radius:var(--dsw-radius-lg);background:var(--dsw-alias-card-fill,var(--dsw-alias-bg-layer-1))}',
      '.dsh-portfolio-attention-head{display:flex;align-items:center;gap:8px;min-width:0;flex-wrap:wrap}',
      '.dsh-portfolio-attention-title{margin:0;min-width:0;color:var(--dsw-alias-label-primary);font-size:14px;font-weight:600;line-height:22px}',
      '.dsh-portfolio-attention-head .dsh-portfolio-btn{margin-left:auto;height:28px;padding:0 10px;font-size:12px}',
      '.dsh-portfolio-attention-note{margin:8px 0 0;color:var(--dsw-alias-label-tertiary);font-size:12px;line-height:18px}',
      '.dsh-portfolio-attention-error{margin:6px 0 0;color:var(--dsw-alias-state-error-primary);font-size:12px;line-height:18px}',
      '.dsh-portfolio-attention-list{display:flex;flex-direction:column;gap:0;margin:6px 0 0;padding:0;list-style:none}',
      '.dsh-portfolio-attention-row{display:flex;align-items:center;gap:10px;min-width:0;padding:8px 0;border-top:.5px solid var(--dsw-alias-border-l1)}',
      '.dsh-portfolio-attention-row:first-child{border-top:0}',
      '.dsh-portfolio-attention-main{flex:1;min-width:0;display:flex;flex-direction:column;gap:2px}',
      '.dsh-portfolio-attention-name{overflow:hidden;white-space:nowrap;text-overflow:ellipsis;color:var(--dsw-alias-label-primary);font-size:13px;line-height:19px}',
      '.dsh-portfolio-attention-meta{overflow:hidden;white-space:nowrap;text-overflow:ellipsis;color:var(--dsw-alias-label-tertiary);font-size:12px;line-height:17px}',
      '.dsh-portfolio-attention-kind{flex:none}',
      '.dsh-portfolio-attention-approval{color:var(--dsw-alias-state-warn-label);background:var(--dsw-alias-state-warn-tertiary)}',
      '.dsh-portfolio-attention-question{color:var(--dsw-alias-state-business-primary)}',
      '.dsh-portfolio-attention-open{flex:none;height:28px;padding:0 10px;font-size:12px}',
      '.dsh-portfolio-custody{display:flex;flex-direction:column;gap:0}',
      '.dsh-portfolio-custody-hint{margin:0 0 14px;color:var(--dsw-alias-label-tertiary);font-size:12px;line-height:18px}',
      '.dsh-portfolio-custody-form{display:flex;align-items:center;gap:6px;flex-wrap:wrap;margin:0 0 14px}',
      '.dsh-portfolio-input{flex:1;min-width:180px;height:32px;padding:0 10px;border:0;border-radius:var(--dsw-radius-sm);background:var(--dsw-alias-bg-base);color:var(--dsw-alias-label-primary);font:inherit;font-size:13px;box-shadow:inset 0 0 0 1px var(--dsw-alias-border-l3)}',
      '.dsh-portfolio-input::placeholder{color:var(--dsw-alias-label-tertiary)}',
      '.dsh-portfolio-select{height:28px;padding:0 8px;border:0;border-radius:var(--dsw-radius-sm);background:var(--dsw-alias-bg-base);color:var(--dsw-alias-label-primary);font:inherit;font-size:12px;box-shadow:inset 0 0 0 1px var(--dsw-alias-border-l3)}',
      '.dsh-portfolio-custody-row{display:flex;align-items:center;gap:8px;min-width:0;flex-wrap:wrap;padding:10px 0;border-top:.5px solid var(--dsw-alias-border-l1)}',
      '.dsh-portfolio-custody-notify{display:inline-flex;align-items:center;gap:4px;color:var(--dsw-alias-label-tertiary);font-size:12px;line-height:17px;cursor:pointer}',
      '.dsh-portfolio-custody-notify input{margin:0;accent-color:var(--dsw-alias-label-primary)}',
      '.dsh-portfolio-custody-row:first-child{border-top:0}',
      '.dsh-portfolio-custody-main{flex:1;min-width:0;display:flex;flex-direction:column;gap:2px}',
      '.dsh-portfolio-custody-name{overflow:hidden;white-space:nowrap;text-overflow:ellipsis;color:var(--dsw-alias-label-primary);font-size:13px;line-height:19px}',
      '.dsh-portfolio-custody-meta{overflow:hidden;white-space:nowrap;text-overflow:ellipsis;color:var(--dsw-alias-label-tertiary);font-size:12px;line-height:17px}',
      '.dsh-portfolio-custody-log{margin-top:18px;padding-top:12px;border-top:.5px solid var(--dsw-alias-border-l1)}',
      '.dsh-portfolio-custody-log .dsh-portfolio-list{font-size:12px;line-height:18px}',
      '.dsh-portfolio-claude{display:flex;flex-direction:column;gap:0}',
      '.dsh-portfolio-claude-hint{margin:0 0 14px;color:var(--dsw-alias-label-tertiary);font-size:12px;line-height:18px}',
      '.dsh-portfolio-claude-list{display:flex;flex-direction:column;gap:8px}',
      '.dsh-portfolio-claude-row{display:flex;align-items:flex-start;gap:10px;min-width:0;flex-wrap:wrap;padding:12px 14px;border-radius:var(--dsw-radius-md);background:var(--dsw-alias-card-fill,var(--dsw-alias-bg-layer-1))}',
      '.dsh-portfolio-claude-main{flex:1;min-width:0;display:flex;flex-direction:column;gap:3px}',
      '.dsh-portfolio-claude-head{display:flex;align-items:center;gap:6px;flex-wrap:wrap}',
      '.dsh-portfolio-claude-time{color:var(--dsw-alias-label-tertiary);font-size:11px;line-height:16px}',
      '.dsh-portfolio-claude-title{color:var(--dsw-alias-label-primary);font-size:14px;font-weight:600;line-height:20px;word-break:break-word}',
      '.dsh-portfolio-claude-detail{color:var(--dsw-alias-label-secondary);font-size:13px;line-height:19px;white-space:pre-wrap;word-break:break-word}',
      '.dsh-portfolio-claude-options{color:var(--dsw-alias-label-tertiary);font-size:12px;line-height:18px;word-break:break-word}',
      '.dsh-portfolio-claude-meta{overflow:hidden;white-space:nowrap;text-overflow:ellipsis;color:var(--dsw-alias-label-tertiary);font-size:11px;line-height:16px}',
      '.dsh-portfolio-claude-actions{flex:none;display:flex;align-items:center}',
      '.dsh-portfolio-claude-question{color:var(--dsw-alias-state-business-primary)}',
      '.dsh-portfolio-claude-plan{color:var(--dsw-alias-state-business-primary)}',
      '.dsh-portfolio-claude-permission{color:var(--dsw-alias-state-warn-label);background:var(--dsw-alias-state-warn-tertiary)}',
      '.dsh-portfolio-claude-notification{color:var(--dsw-alias-label-secondary)}',
      '.dsh-portfolio-tabs{display:flex;align-items:center;gap:2px;min-width:0;flex-wrap:wrap;border-bottom:.5px solid var(--dsw-alias-border-l1);margin:0 0 14px}',
      '.dsh-portfolio-tab{position:relative;height:34px;padding:0 10px;border:0;background:transparent;color:var(--dsw-alias-label-tertiary);font:inherit;font-size:13px;white-space:nowrap;cursor:pointer}',
      '.dsh-portfolio-tab:hover{color:var(--dsw-alias-label-primary)}',
      '.dsh-portfolio-tab[aria-selected="true"]{color:var(--dsw-alias-label-primary);font-weight:600}',
      '.dsh-portfolio-tab[aria-selected="true"]::after{content:"";position:absolute;left:8px;right:8px;bottom:-.5px;height:2px;border-radius:2px;background:var(--dsw-alias-label-primary)}',
      '.dsh-portfolio-error{display:flex;align-items:flex-start;gap:10px;margin:0 0 14px;padding:10px 12px;border-radius:var(--dsw-radius-md);background:var(--dsw-alias-state-error-tertiary,rgba(236,19,19,.08));color:var(--dsw-alias-state-error-primary);font-size:13px;line-height:19px;word-break:break-word;flex-wrap:wrap}',
      '.dsh-portfolio-error-text{flex:1;min-width:200px}',
      '.dsh-portfolio-empty{padding:40px 8px;text-align:center;color:var(--dsw-alias-label-tertiary);font-size:13px;line-height:20px}',
      '.dsh-portfolio-loading{padding:40px 8px;text-align:center;color:var(--dsw-alias-label-tertiary)}',
      '.dsh-portfolio-grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(320px,1fr));gap:12px;align-items:start}',
      '.dsh-portfolio-card{min-width:0;padding:14px 16px 16px;border-radius:var(--dsw-radius-lg);background:var(--dsw-alias-card-fill,var(--dsw-alias-bg-layer-1))}',
      '.dsh-portfolio-card-meta{display:flex;align-items:center;gap:6px;flex-wrap:wrap;color:var(--dsw-alias-label-tertiary);font-size:11px;line-height:16px}',
      '.dsh-portfolio-project{max-width:50%;overflow:hidden;white-space:nowrap;text-overflow:ellipsis}',
      '.dsh-portfolio-badge{display:inline-flex;align-items:center;height:18px;padding:0 6px;border-radius:4px;background:var(--dsw-alias-bg-module-platform);color:var(--dsw-alias-label-secondary);font-size:11px;line-height:18px;white-space:nowrap}',
      '.dsh-portfolio-badge-current{color:var(--dsw-alias-state-business-primary)}',
      '.dsh-portfolio-badge-p0{color:var(--dsw-alias-state-error-primary)}',
      '.dsh-portfolio-badge-p1{color:var(--dsw-alias-state-warn-label)}',
      '.dsh-portfolio-badge-r3{color:var(--dsw-alias-state-warn-label);background:var(--dsw-alias-state-warn-tertiary)}',
      '.dsh-portfolio-card-title{margin-top:4px;color:var(--dsw-alias-label-primary);font-size:15px;font-weight:600;line-height:22px;word-break:break-word}',
      '.dsh-portfolio-card-question{margin-top:2px;color:var(--dsw-alias-label-secondary);font-size:13px;line-height:19px;word-break:break-word}',
      '.dsh-portfolio-rec{margin-top:4px;color:var(--dsw-alias-label-tertiary);font-size:12px;line-height:18px;word-break:break-word}',
      '.dsh-portfolio-options{display:flex;flex-wrap:wrap;gap:6px;margin-top:10px}',
      '.dsh-portfolio-option{display:inline-flex;flex-direction:column;align-items:flex-start;min-width:0;max-width:100%;padding:6px 10px;border:0;border-radius:var(--dsw-radius-sm);background:var(--dsw-alias-bg-base);color:var(--dsw-alias-label-primary);box-shadow:inset 0 0 0 1px var(--dsw-alias-border-l3);font:inherit;font-size:12px;line-height:17px;text-align:left;cursor:pointer}',
      '.dsh-portfolio-option:hover:not(:disabled){background:var(--dsw-alias-interactive-bg-hover)}',
      '.dsh-portfolio-option:disabled{opacity:.5;cursor:default}',
      '.dsh-portfolio-option-recommended{box-shadow:inset 0 0 0 1px var(--dsw-alias-border-selected)}',
      '.dsh-portfolio-option-desc{color:var(--dsw-alias-label-tertiary);font-size:11px;line-height:15px;white-space:normal;word-break:break-word}',
      '.dsh-portfolio-card-foot{display:flex;align-items:center;gap:8px;margin-top:10px;flex-wrap:wrap}',
      '.dsh-portfolio-time{color:var(--dsw-alias-label-tertiary);font-size:12px;line-height:18px}',
      '.dsh-portfolio-confirm{display:flex;align-items:flex-start;gap:10px;margin-top:10px;padding:9px 10px;border-radius:var(--dsw-radius-sm);background:var(--dsw-alias-state-warn-tertiary);color:var(--dsw-alias-label-primary);font-size:12px;line-height:18px;flex-wrap:wrap}',
      '.dsh-portfolio-confirm-text{flex:1;min-width:180px;word-break:break-word}',
      '.dsh-portfolio-confirm-text strong{color:var(--dsw-alias-state-warn-label);margin-right:4px}',
      '.dsh-portfolio-confirm-actions{display:flex;gap:6px;margin-left:auto}',
      '.dsh-portfolio-rows{display:flex;flex-direction:column;gap:2px}',
      '.dsh-portfolio-row{display:flex;align-items:center;gap:12px;min-width:0;width:100%;padding:10px 12px;border:0;border-radius:var(--dsw-radius-sm);background:transparent;color:inherit;font:inherit;text-align:left;cursor:pointer}',
      '.dsh-portfolio-row:hover{background:var(--dsw-alias-interactive-bg-hover)}',
      '.dsh-portfolio-row-main{flex:1;min-width:0;display:flex;flex-direction:column;gap:2px}',
      '.dsh-portfolio-row-title{overflow:hidden;white-space:nowrap;text-overflow:ellipsis;color:var(--dsw-alias-label-primary);font-size:14px;line-height:20px}',
      '.dsh-portfolio-row-sub{overflow:hidden;white-space:nowrap;text-overflow:ellipsis;color:var(--dsw-alias-label-tertiary);font-size:12px;line-height:17px}',
      '.dsh-portfolio-row-side{flex:none;display:flex;align-items:center;gap:6px}',
      '.dsh-portfolio-detail-head{display:flex;align-items:center;gap:8px;margin-bottom:10px}',
      '.dsh-portfolio-history{display:flex;flex-direction:column;gap:4px}',
      '.dsh-portfolio-history-item{min-width:0;border-radius:var(--dsw-radius-md);background:var(--dsw-alias-card-fill,var(--dsw-alias-bg-layer-1))}',
      '.dsh-portfolio-history-row{display:block;width:100%;min-width:0;padding:11px 14px;border:0;border-radius:var(--dsw-radius-md);background:transparent;color:inherit;font:inherit;text-align:left;cursor:pointer}',
      '.dsh-portfolio-history-row:hover{background:var(--dsw-alias-interactive-bg-hover)}',
      '.dsh-portfolio-history-title{display:flex;align-items:center;gap:6px;min-width:0;color:var(--dsw-alias-label-primary);font-size:14px;line-height:20px}',
      '.dsh-portfolio-history-title span:first-child{min-width:0;overflow:hidden;white-space:nowrap;text-overflow:ellipsis}',
      '.dsh-portfolio-history-sub{margin-top:2px;overflow:hidden;white-space:nowrap;text-overflow:ellipsis;color:var(--dsw-alias-label-tertiary);font-size:12px;line-height:17px}',
      '.dsh-portfolio-history-body{padding:0 14px 14px}',
      '.dsh-portfolio-history-body .dsh-portfolio-section:first-child{margin-top:4px}',
      '.dsh-portfolio-section{margin-top:8px;color:var(--dsw-alias-label-secondary);font-size:13px;line-height:19px;word-break:break-word}',
      '.dsh-portfolio-section-title{color:var(--dsw-alias-label-tertiary);font-size:11px;line-height:16px;text-transform:uppercase;letter-spacing:.02em}',
      '.dsh-portfolio-list{margin:4px 0 0;padding-left:18px;color:var(--dsw-alias-label-secondary);font-size:13px;line-height:19px;word-break:break-word}',
      '.dsh-portfolio-list li{margin:2px 0}',
      '.dsh-portfolio-artifact{display:flex;gap:8px;min-width:0;font-size:13px;line-height:19px}',
      '.dsh-portfolio-artifact-key{flex:none;color:var(--dsw-alias-label-tertiary)}',
      '.dsh-portfolio-artifact-value{min-width:0;overflow-wrap:anywhere}',
      '.dsh-portfolio-link{color:var(--dsw-alias-link);text-decoration:none;overflow-wrap:anywhere}',
      '.dsh-portfolio-link:hover{text-decoration:underline}',
      '@media (max-width:640px){.dsh-portfolio-stats{grid-template-columns:repeat(2,minmax(0,1fr))}.dsh-portfolio-grid{grid-template-columns:minmax(0,1fr)}}',
      '@media (max-width:520px){.dsh-portfolio-inner{padding:calc(20px + var(--dsh-frame-top-clearance,0px)) 16px 32px}.dsh-portfolio-title{font-size:21px;line-height:28px}.dsh-portfolio-head{gap:10px}.dsh-portfolio-attention-row{flex-wrap:wrap}.dsh-portfolio-attention-main{flex-basis:calc(100% - 64px)}.dsh-portfolio-attention-open{margin-left:auto}}',
    ].join('')

    /**
     * @param value - ISO timestamp.
     * @param locale - active locale tag.
     * @returns a short local time, or the raw value when unparseable.
     */
    function formatTime(value, locale) {
      if (typeof value !== 'string' || value.trim() === '') return ''
      const date = new Date(value)
      if (Number.isNaN(date.getTime())) return value
      try {
        return new Intl.DateTimeFormat(locale === 'zh' ? 'zh-CN' : 'en', {
          month: '2-digit',
          day: '2-digit',
          hour: '2-digit',
          minute: '2-digit',
          hour12: false,
        }).format(date)
      } catch {
        return value
      }
    }

    /**
     * Tomorrow at 10:00 in the browser's zone, RFC 3339 with an offset so the
     * Host/CLI parser accepts it.
     * @returns the default defer timestamp.
     */
    function defaultUntil() {
      const now = new Date()
      const date = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1, 10, 0, 0, 0)
      const pad = value => String(value).padStart(2, '0')
      const offset = -date.getTimezoneOffset()
      const sign = offset >= 0 ? '+' : '-'
      const absolute = Math.abs(offset)
      return `${String(date.getFullYear())}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`
        + `T${pad(date.getHours())}:${pad(date.getMinutes())}:${pad(date.getSeconds())}`
        + `${sign}${pad(Math.floor(absolute / 60))}:${pad(absolute % 60)}`
    }

    /**
     * @param error - a rejected value or Host failure body.
     * @returns a readable message.
     */
    function errorMessage(error) {
      if (error instanceof Error) return error.message
      if (error !== null && typeof error === 'object' && typeof error.message === 'string') return error.message
      return String(error)
    }

    /**
     * @param value - unknown value.
     * @returns whether it is a plain object.
     */
    function isRecord(value) {
      return typeof value === 'object' && value !== null && !Array.isArray(value)
    }

    /** Severity order for a Session's pending input; lower wins. */
    const ATTENTION_KIND_ORDER = { approval: 0, question: 1, other: 2 }
    /** Most recent unarchived Sessions whose passive state is read per scan. */
    const ATTENTION_LIMIT = 30
    /** Per-session `session.state` bound; a hung read must not stall the batch. */
    const ATTENTION_CALL_TIMEOUT_MS = 10_000

    /**
     * @param value - a path string.
     * @returns the path without trailing slashes, or '' when absent.
     */
    function normalizePath(value) {
      if (typeof value !== 'string') return ''
      const trimmed = value.trim()
      if (trimmed === '') return ''
      const stripped = trimmed.replace(/\/+$/, '')
      return stripped === '' ? '/' : stripped
    }

    /**
     * @param value - a path string.
     * @returns its last segment, or ''.
     */
    function baseName(value) {
      const path = normalizePath(value)
      if (path === '' || path === '/') return ''
      const parts = path.split('/').filter(Boolean)
      return parts[parts.length - 1] ?? ''
    }

    /**
     * Client list rows call the identity `id`; the Host summary calls it
     * `sessionId`. Accept both so the pure helpers also fit Host-shaped tests.
     * @param row - Session summary.
     * @returns its id, or ''.
     */
    function sessionIdOf(row) {
      if (!isRecord(row)) return ''
      if (typeof row.id === 'string') return row.id
      if (typeof row.sessionId === 'string') return row.sessionId
      return ''
    }

    /**
     * @param pendingInput - `SessionState.pendingInput`.
     * @returns the highest-priority kind, or null when nothing pends.
     */
    function highestPendingKind(pendingInput) {
      if (!Array.isArray(pendingInput)) return null
      if (pendingInput.includes('approval')) return 'approval'
      if (pendingInput.includes('question')) return 'question'
      if (pendingInput.includes('other')) return 'other'
      return null
    }

    /**
     * @param workspaces - Workspace snapshot.
     * @param sessionId - Session identity.
     * @returns the Workspace that accounts the Session, or null.
     */
    function owningWorkspace(workspaces, sessionId) {
      const items = isRecord(workspaces) && Array.isArray(workspaces.items) ? workspaces.items : []
      return items.find(item => isRecord(item)
        && Array.isArray(item.sessionIds)
        && item.sessionIds.includes(sessionId)) ?? null
    }

    /**
     * Match a Session path to a registered portfolio project by canonical
     * equality or ancestor path. The longest matching workspace wins.
     * @param path - Workspace/cwd path.
     * @param projects - `today.projects`.
     * @returns `{projectId, projectName}`; both null when unregistered.
     */
    function projectForPath(path, projects) {
      const target = normalizePath(path)
      if (target === '') return { projectId: null, projectName: null }
      let match = null
      for (const project of Array.isArray(projects) ? projects : []) {
        if (!isRecord(project)) continue
        const base = normalizePath(project.workspace)
        if (base === '') continue
        const contains = base === '/'
          ? target.startsWith('/')
          : target === base || target.startsWith(`${base}/`)
        if (!contains) continue
        if (match === null || base.length > match.base.length) match = { base, project }
      }
      if (match === null) return { projectId: null, projectName: null }
      return {
        projectId: typeof match.project.id === 'string' ? match.project.id : null,
        projectName: typeof match.project.name === 'string' ? match.project.name : null,
      }
    }

    /**
     * Filter the Session list down to readable candidates, newest first.
     * @param sessionsSnapshot - `ctx.sessions.list.getSnapshot()`.
     * @param workspacesSnapshot - `ctx.workspaces.list.getSnapshot()`.
     * @returns at most `ATTENTION_LIMIT` candidates.
     */
    function collectSessionCandidates(sessionsSnapshot, workspacesSnapshot) {
      const byId = isRecord(sessionsSnapshot) && isRecord(sessionsSnapshot.byId) ? sessionsSnapshot.byId : {}
      const ids = isRecord(sessionsSnapshot) && Array.isArray(sessionsSnapshot.ids)
        ? sessionsSnapshot.ids
        : Object.keys(byId)
      const archived = new Set(
        isRecord(workspacesSnapshot) && Array.isArray(workspacesSnapshot.archivedSessionIds)
          ? workspacesSnapshot.archivedSessionIds
          : [],
      )
      const candidates = []
      for (const listedId of ids) {
        const row = byId[listedId]
        if (!isRecord(row)) continue
        const sessionId = sessionIdOf(row)
        if (sessionId === '' || archived.has(sessionId)) continue
        if (row.blank === true) continue
        if (row.origin === 'subagent') continue
        // The Client list omits this Host field; an explicit false still excludes.
        if (row.agentAvailable === false) continue
        candidates.push({ sessionId, summary: row })
      }
      candidates.sort((left, right) => updatedAtOf(right.summary) - updatedAtOf(left.summary))
      return candidates.slice(0, ATTENTION_LIMIT)
    }

    /**
     * @param summary - Session summary.
     * @returns millisecond timestamp, or 0.
     */
    function updatedAtOf(summary) {
      const value = isRecord(summary) ? summary.updatedAt : undefined
      if (Number.isFinite(value)) return value
      if (typeof value === 'string') {
        const parsed = Date.parse(value)
        return Number.isNaN(parsed) ? 0 : parsed
      }
      return 0
    }

    /**
     * Turn one candidate plus its passive state into a display row.
     * @param candidate - `{sessionId, summary}`.
     * @param state - `SessionState`.
     * @param workspaces - Workspace snapshot.
     * @param projects - `today.projects`.
     * @returns the row, or null when nothing pends.
     */
    function attentionItemOf(candidate, state, workspaces, projects) {
      const kind = highestPendingKind(isRecord(state) ? state.pendingInput : null)
      if (kind === null) return null
      const summary = candidate.summary
      const workspace = owningWorkspace(workspaces, candidate.sessionId)
      const cwd = typeof summary.cwd === 'string' ? summary.cwd : ''
      const workspacePath = workspace !== null && typeof workspace.path === 'string' && workspace.path !== ''
        ? workspace.path
        : cwd
      const workspaceTitle = workspace !== null && typeof workspace.title === 'string' && workspace.title !== ''
        ? workspace.title
        : baseName(workspacePath)
      const durableTitle = typeof summary.title === 'string' ? summary.title.trim() : ''
      const title = durableTitle !== ''
        ? durableTitle
        : workspaceTitle !== '' ? workspaceTitle : baseName(cwd)
      const project = projectForPath(workspacePath, projects)
      return {
        sessionId: candidate.sessionId,
        title: title === '' ? null : title,
        kind,
        workspace: workspacePath === '' ? null : workspacePath,
        workspaceTitle: workspaceTitle === '' ? null : workspaceTitle,
        projectId: project.projectId,
        projectName: project.projectName,
        updatedAt: updatedAtOf(summary),
      }
    }

    /**
     * Assemble ready rows: skip candidates without a readable state, one row per
     * Session, sorted approval → question → other then newest first.
     * @param candidates - `collectSessionCandidates` output.
     * @param states - Map of sessionId → `SessionState`.
     * @param workspaces - Workspace snapshot.
     * @param projects - `today.projects`.
     * @returns the sorted rows.
     */
    function assembleAttention(candidates, states, workspaces, projects) {
      const items = []
      for (const candidate of Array.isArray(candidates) ? candidates : []) {
        if (!(states instanceof Map) || !states.has(candidate.sessionId)) continue
        const item = attentionItemOf(candidate, states.get(candidate.sessionId), workspaces, projects)
        if (item !== null) items.push(item)
      }
      items.sort((left, right) => (ATTENTION_KIND_ORDER[left.kind] - ATTENTION_KIND_ORDER[right.kind])
        || (right.updatedAt - left.updatedAt))
      return items
    }

    /**
     * @param projects - `today.projects`.
     * @returns normalized `{id, name, workspace}` rows for remapping.
     */
    function normalizeProjects(projects) {
      return (Array.isArray(projects) ? projects : [])
        .filter(isRecord)
        .map(project => ({
          id: typeof project.id === 'string' ? project.id : null,
          name: typeof project.name === 'string' ? project.name : null,
          workspace: typeof project.workspace === 'string' ? project.workspace : null,
        }))
    }

    /**
     * @param error - a rejection or failure object.
     * @returns whether the read was cancelled by an AbortSignal.
     */
    function isAbortError(error) {
      return isRecord(error) && error.name === 'AbortError'
    }

    /**
     * Combine a caller lifetime with a per-call timeout when the platform
     * supports `AbortSignal.any`.
     * @param signal - caller lifetime.
     * @param timeoutMs - per-call bound.
     * @returns the signal to pass to the Remote call.
     */
    function boundedSignal(signal, timeoutMs) {
      if (typeof AbortSignal === 'function' && typeof AbortSignal.any === 'function'
        && typeof AbortSignal.timeout === 'function') {
        return AbortSignal.any([signal, AbortSignal.timeout(timeoutMs)])
      }
      return signal
    }

    return {
      inject: ['slots', 'locale', 'connection', 'sessions', 'workspaces', 'remote', 'remote.session', 'uiWorkspace'],
      apply(ctx) {
        const t = ctx.locale.bind(NS)
        ctx.effect(() => ctx.locale.register(NS, 'en', EN), 'portfolio: English copy')
        ctx.effect(() => ctx.locale.register(NS, 'zh', ZH), 'portfolio: Chinese copy')

        // Root attention store: the scan lifecycle belongs to the plugin, not to
        // the page, so the sidebar dot keeps working while the user is elsewhere.
        // A page mount/unmount never restarts it; only plugin disposal aborts it.
        let attentionState = { status: 'loading', items: [], error: null }
        let attentionProjects = []
        let attentionProjectKey = ''
        let attentionScanning = false
        let attentionController = null
        let attentionDisposed = false
        const attentionListeners = new Set()
        const publishAttention = () => {
          for (const listener of [...attentionListeners]) listener()
        }
        const attentionStore = {
          getSnapshot: () => attentionState,
          subscribe: (listener) => {
            attentionListeners.add(listener)
            return () => {
              attentionListeners.delete(listener)
            }
          },
          refresh: () => {
            void scanSessionAttention()
          },
          setProjects: (projects) => {
            const next = normalizeProjects(projects)
            const key = next.map(project => `${project.id ?? ''}\u0000${project.workspace ?? ''}\u0000${project.name ?? ''}`).join('\u0001')
            if (key === attentionProjectKey) return
            attentionProjectKey = key
            attentionProjects = next
            if (attentionState.items.length === 0) return
            const items = attentionState.items.map(item => ({
              ...item,
              ...projectForPath(item.workspace ?? '', attentionProjects),
            }))
            attentionState = { ...attentionState, items }
            publishAttention()
          },
        }

        /**
         * Read Session/Workspace snapshots, then ask each candidate for its
         * passive state. One failed Session read is skipped; losing every read
         * (or a snapshot) fails only this area.
         * @param signal - scan lifetime.
         * @returns the ready row set.
         */
        async function readSessionAttention(signal) {
          const sessionsSnapshot = ctx.sessions.list.getSnapshot()
          const workspacesSnapshot = ctx.workspaces.list.getSnapshot()
          if (!isRecord(sessionsSnapshot)) throw new Error(t('attentionError'))
          if (isRecord(workspacesSnapshot) && workspacesSnapshot.state === 'error') {
            throw new Error(t('attentionError'))
          }
          if (!isRecord(ctx.remote) || !isRecord(ctx.remote.session)
            || typeof ctx.remote.session.state !== 'function') {
            throw new Error(t('attentionError'))
          }
          const candidates = collectSessionCandidates(sessionsSnapshot, workspacesSnapshot)
          if (candidates.length === 0) return []
          const results = await Promise.allSettled(candidates.map(async candidate => {
            const answer = await ctx.remote.session.state(
              { sessionId: candidate.sessionId },
              boundedSignal(signal, ATTENTION_CALL_TIMEOUT_MS),
            )
            return { candidate, answer }
          }))
          if (signal.aborted) throw new DOMException('aborted', 'AbortError')
          const states = new Map()
          for (const result of results) {
            if (result.status !== 'fulfilled') continue
            const { candidate, answer } = result.value
            if (!isRecord(answer) || answer.ok !== true || !isRecord(answer.value)) continue
            states.set(candidate.sessionId, answer.value)
          }
          if (states.size === 0) {
            // The Client list may strip `agentAvailable`; in that case cold
            // Sessions with no readable state are expected. Only report an
            // error when the list explicitly claimed a live Agent and every
            // state read still failed.
            const knownLive = candidates.some(candidate => candidate.summary.agentAvailable === true)
            if (knownLive) throw new Error(t('attentionError'))
            return []
          }
          return assembleAttention(candidates, states, workspacesSnapshot, attentionProjects)
        }

        /** Run one scan; skips while hidden, in flight, or disposed. */
        async function scanSessionAttention() {
          if (attentionDisposed || attentionScanning) return
          if (typeof document !== 'undefined' && document.hidden) return
          attentionScanning = true
          const controller = new AbortController()
          attentionController = controller
          try {
            const items = await readSessionAttention(controller.signal)
            if (attentionDisposed || controller.signal.aborted) return
            attentionState = { status: 'ready', items, error: null }
            publishAttention()
          } catch (error) {
            if (attentionDisposed || isAbortError(error)) return
            attentionState = {
              ...attentionState,
              status: 'error',
              error: errorMessage(error),
            }
            publishAttention()
          } finally {
            if (attentionController === controller) attentionController = null
            attentionScanning = false
          }
        }

        ctx.effect(() => {
          attentionDisposed = false
          void scanSessionAttention()
          const timer = window.setInterval(() => {
            if (!document.hidden) void scanSessionAttention()
          }, POLL_MS)
          const onVisibility = () => {
            if (!document.hidden) void scanSessionAttention()
          }
          document.addEventListener('visibilitychange', onVisibility)
          return () => {
            attentionDisposed = true
            window.clearInterval(timer)
            document.removeEventListener('visibilitychange', onVisibility)
            attentionController?.abort()
          }
        }, 'portfolio: session attention scan')

        const activeLocale = () => {
          try {
            return ctx.locale.getSnapshot().active
          } catch {
            return 'zh'
          }
        }

        /**
         * Call the bundle's Host route through the shared Connection channel.
         * @param payload - action payload.
         * @returns the connection result.
         */
        async function callHost(payload) {
          const controller = new AbortController()
          const timer = window.setTimeout(() => controller.abort(), REQUEST_TIMEOUT_MS)
          try {
            return await ctx.connection.rpc.call(CHANNEL, ENDPOINT, payload, controller.signal)
          } finally {
            window.clearTimeout(timer)
          }
        }

        /**
         * The full page in the main column. Mounted only while its main panel is
         * selected; polling also checks panel selection and document visibility.
         * @param props - slot locale seat plus standard `usePanelInfo`.
         * @returns the page.
         */
        function PortfolioPage(props) {
          const tr = props.t
          const panelActive = props.usePanelInfo(info => info.activePanelId === PANEL_ID)
          const attention = React.useSyncExternalStore(attentionStore.subscribe, attentionStore.getSnapshot)
          const [snapshot, setSnapshot] = React.useState({ status: 'loading', data: null, error: null })
          const [lastLoadedAt, setLastLoadedAt] = React.useState(null)
          const [tab, setTab] = React.useState('batch')
          const [openedId, setOpenedId] = React.useState(null)
          const [historyOpenId, setHistoryOpenId] = React.useState(null)
          const [confirm, setConfirm] = React.useState(null)
          const [acting, setActing] = React.useState(null)
          const [actionError, setActionError] = React.useState(null)
          const [custodyInput, setCustodyInput] = React.useState('')
          const [custodyAutonomy, setCustodyAutonomy] = React.useState('L1')
          const [custodyBusy, setCustodyBusy] = React.useState(null)
          const inFlight = React.useRef(false)
          const reloadQueued = React.useRef(false)
          const mounted = React.useRef(true)
          // Slot props may hand us a fresh `t` on each render; keep the latest
          // one behind a ref so `load` and its polling effect stay stable.
          const trRef = React.useRef(tr)
          trRef.current = tr

          React.useEffect(() => () => {
            mounted.current = false
          }, [])

          const load = React.useCallback(async () => {
            if (inFlight.current) {
              reloadQueued.current = true
              return
            }
            inFlight.current = true
            const currentTr = trRef.current
            try {
              const answer = await callHost({ action: 'snapshot' })
              if (!mounted.current) return
              if (answer !== null && typeof answer === 'object' && answer.ok === true) {
                setSnapshot({ status: 'ready', data: answer.value, error: null })
                setLastLoadedAt(Date.now())
              } else {
                const error = isRecord(answer) && isRecord(answer.error)
                  ? answer.error
                  : { code: 'portfolio/transport', message: currentTr('unknownError') }
                setSnapshot(previous => ({ status: 'error', data: previous.data, error }))
              }
            } catch {
              if (!mounted.current) return
              setSnapshot(previous => ({
                status: 'error',
                data: previous.data,
                error: { code: 'portfolio/transport', message: currentTr('connectionFailed') },
              }))
            } finally {
              inFlight.current = false
              if (mounted.current && reloadQueued.current) {
                reloadQueued.current = false
                void load()
              }
            }
          }, [])

          React.useEffect(() => {
            if (!panelActive) return undefined
            void load()
            const timer = window.setInterval(() => {
              if (!document.hidden) void load()
            }, POLL_MS)
            const onVisibility = () => {
              if (!document.hidden) void load()
            }
            document.addEventListener('visibilitychange', onVisibility)
            return () => {
              window.clearInterval(timer)
              document.removeEventListener('visibilitychange', onVisibility)
            }
          }, [panelActive, load])

          const data = snapshot.data
          const today = isRecord(data) && isRecord(data.today) ? data.today : null
          const backlog = isRecord(data) && isRecord(data.backlog) ? data.backlog : null
          const due = isRecord(data) && isRecord(data.due) ? data.due : null
          const errors = isRecord(data) && isRecord(data.errors) ? data.errors : {}
          const batchCards = today !== null && isRecord(today.next_batch) && Array.isArray(today.next_batch.decisions)
            ? today.next_batch.decisions
            : []
          const openCards = backlog !== null && Array.isArray(backlog.open) ? backlog.open : []
          const historyCards = backlog !== null && Array.isArray(backlog.history) ? backlog.history : []
          const counts = backlog !== null && isRecord(backlog.counts) ? backlog.counts : {}
          const pendingCount = openCards.length
          const historyCount = Number.isFinite(counts.history) ? counts.history : historyCards.length
          const dueCount = due !== null && Number.isFinite(due.due_decisions) ? due.due_decisions : null
          const batchIds = new Set(batchCards.map(card => card.id))
          const projectNames = new Map()
          if (today !== null && Array.isArray(today.projects)) {
            for (const project of today.projects) {
              if (isRecord(project) && typeof project.id === 'string') projectNames.set(project.id, project.name)
            }
          }
          const locale = activeLocale()
          const projectList = today !== null && Array.isArray(today.projects) ? today.projects : []
          const projectKey = projectList
            .map(project => (isRecord(project) ? `${project.id ?? ''}\u0000${project.workspace ?? ''}\u0000${project.name ?? ''}` : ''))
            .join('\u0001')
          const custody = isRecord(data) && isRecord(data.custody) ? data.custody : null
          const custodyEntries = custody !== null && Array.isArray(custody.entries)
            ? custody.entries.filter(isRecord)
            : []
          const custodyLog = custody !== null && Array.isArray(custody.log)
            ? custody.log.filter(isRecord)
            : []
          const custodyById = new Map()
          for (const entry of custodyEntries) {
            if (typeof entry.session_id === 'string') custodyById.set(entry.session_id, entry)
          }
          const claude = isRecord(data) && isRecord(data.claude) ? data.claude : null
          const claudeEvents = claude !== null && Array.isArray(claude.events)
            ? claude.events.filter(isRecord)
            : []
          const claudeError = claude !== null && typeof claude.error === 'string' ? claude.error : null
          // Projects arrive with the Host snapshot; remap scan rows without
          // restarting the root scan.
          React.useEffect(() => {
            attentionStore.setProjects(projectList)
          }, [projectKey])
          const errorSummary = snapshot.status === 'error'
            ? snapshot.error?.message ?? tr('unknownError')
            : null

          /** @param card - decision row. @returns its project display name. */
          function projectName(card) {
            if (typeof card.project_name === 'string' && card.project_name !== '') return card.project_name
            return projectNames.get(card.project_id) ?? card.project_id ?? ''
          }

          /** @param card - decision row. @returns the localized status label. */
          function statusLabel(card) {
            if (card.status === 'open') return tr('statusOpen')
            if (card.status === 'deferred') return tr('statusDeferred')
            if (card.status === 'decided') return tr('statusDecided')
            if (card.status === 'expired') return tr('statusExpired')
            if (card.status === 'cancelled') return tr('statusCancelled')
            return tr('statusUnknown')
          }

          /** @param card - decision row. @returns the localized class label. */
          function classLabel(card) {
            const labels = {
              general: tr('classGeneral'),
              local_code: tr('classLocalCode'),
              tests_docs: tr('classTestsDocs'),
              dep_patch: tr('classDepPatch'),
              dev_config: tr('classDevConfig'),
              architecture: tr('classArchitecture'),
              schema: tr('classSchema'),
              external: tr('classExternal'),
              production: tr('classProduction'),
            }
            return labels[card.class] ?? (card.class ?? '')
          }

          /** @param outcome - outcome object. @returns the localized outcome status. */
          function outcomeLabel(outcome) {
            const status = isRecord(outcome) ? outcome.status : undefined
            const labels = {
              success: tr('outcomeSuccess'),
              failure: tr('outcomeFailure'),
              partial: tr('outcomePartial'),
              reverted: tr('outcomeReverted'),
            }
            return labels[status] ?? (typeof status === 'string' && status !== '' ? status : tr('noOutcome'))
          }

          /** @param card - decision row. @returns the deadline/status hint. */
          function timeHint(card) {
            if (typeof card.deadline === 'string' && card.deadline !== '') {
              const time = formatTime(card.deadline, locale)
              return card.status === 'deferred' ? tr('deferredUntil', { time }) : tr('deadline', { time })
            }
            return tr('noDeadline')
          }

          /** @param card - decision row. @returns recommendation text. */
          function recommendationText(card) {
            const recommendation = isRecord(card.recommendation) ? card.recommendation : null
            if (recommendation === null || typeof recommendation.option_id !== 'string') return ''
            const option = Array.isArray(card.options)
              ? card.options.find(item => isRecord(item) && item.id === recommendation.option_id)
              : undefined
            const label = isRecord(option) && typeof option.label === 'string'
              ? option.label
              : recommendation.option_id
            return Number.isFinite(recommendation.confidence)
              ? tr('recommendation', { option: label, confidence: recommendation.confidence })
              : tr('recommendationPlain', { option: label })
          }

          /**
           * Send one decide call. R3 only reaches this path with confirm_r3 true.
           * @param card - decision row.
           * @param optionId - chosen option.
           * @param confirmR3 - whether the human confirmed an R3 card.
           */
          async function decide(card, optionId, confirmR3) {
            if (acting !== null) return
            setActing(card.id)
            setActionError(null)
            try {
              const answer = await callHost({
                action: 'decide',
                id: card.id,
                option_id: optionId,
                note: null,
                confirm_r3: confirmR3 === true,
              })
              if (!mounted.current) return
              if (!isRecord(answer) || answer.ok !== true) {
                const code = isRecord(answer) && isRecord(answer.error) ? answer.error.code : undefined
                if (code === 'portfolio/not-found' || code === 'portfolio/not-actionable') {
                  setConfirm(null)
                  setOpenedId(null)
                  setActionError(tr('notFound'))
                  await load()
                } else if (code === 'portfolio/r3-confirm-required') {
                  setActionError(tr('r3Required'))
                } else {
                  const message = isRecord(answer) && isRecord(answer.error)
                    ? answer.error.message ?? tr('unknownError')
                    : tr('unknownError')
                  setActionError(tr('requestFailed', { message }))
                }
                return
              }
              setConfirm(null)
              setOpenedId(null)
              await load()
            } catch {
              if (!mounted.current) return
              setActionError(tr('requestFailed', { message: tr('connectionFailed') }))
            } finally {
              if (mounted.current) setActing(null)
            }
          }

          /**
           * Defer a card to tomorrow 10:00 through the Host route.
           * @param card - decision row.
           */
          async function defer(card) {
            if (acting !== null) return
            setActing(card.id)
            setActionError(null)
            try {
              const answer = await callHost({
                action: 'defer',
                id: card.id,
                until: defaultUntil(),
                reason: tr('deferReason'),
              })
              if (!mounted.current) return
              if (!isRecord(answer) || answer.ok !== true) {
                const message = isRecord(answer) && isRecord(answer.error)
                  ? answer.error.message ?? tr('unknownError')
                  : tr('unknownError')
                setActionError(tr('requestFailed', { message }))
                return
              }
              setConfirm(null)
              setOpenedId(null)
              await load()
            } catch {
              if (!mounted.current) return
              setActionError(tr('requestFailed', { message: tr('connectionFailed') }))
            } finally {
              if (mounted.current) setActing(null)
            }
          }

          /**
           * Pick an option: non-R3 sends immediately, R3 asks for confirmation.
           * @param card - decision row.
           * @param optionId - chosen option.
           */
          function chooseOption(card, optionId) {
            setActionError(null)
            if (card.risk_class === 'R3') {
              setConfirm({ id: card.id, optionId })
              return
            }
            void decide(card, optionId, false)
          }

          /** @param card - decision row. @returns the option buttons. */
          function optionButtons(card) {
            const options = Array.isArray(card.options) ? card.options : []
            const recommended = isRecord(card.recommendation) ? card.recommendation.option_id : undefined
            return options.map(option => {
              if (!isRecord(option) || typeof option.id !== 'string') return null
              const isRecommended = option.id === recommended
              return h('button', {
                key: option.id,
                type: 'button',
                className: `dsh-portfolio-option${isRecommended ? ' dsh-portfolio-option-recommended' : ''}`,
                disabled: acting !== null,
                'aria-label': typeof option.label === 'string' ? option.label : option.id,
                onClick: () => chooseOption(card, option.id),
              },
              h('span', { className: 'dsh-portfolio-option-label' }, option.label ?? option.id),
              typeof option.description === 'string' && option.description !== ''
                ? h('span', { className: 'dsh-portfolio-option-desc' }, option.description)
                : null)
            })
          }

          /** @param card - decision row. @returns the metadata badges. */
          function cardBadges(card) {
            const badges = [
              h('span', {
                key: 'priority',
                className: `dsh-portfolio-badge${card.priority === 'P0' ? ' dsh-portfolio-badge-p0' : card.priority === 'P1' ? ' dsh-portfolio-badge-p1' : ''}`,
              }, card.priority ?? ''),
              h('span', {
                key: 'risk',
                className: `dsh-portfolio-badge${card.risk_class === 'R3' ? ' dsh-portfolio-badge-r3' : ''}`,
              }, card.risk_class ?? ''),
              h('span', { key: 'class', className: 'dsh-portfolio-badge' }, classLabel(card)),
            ]
            if (batchIds.has(card.id)) {
              badges.push(h('span', {
                key: 'batch',
                className: 'dsh-portfolio-badge dsh-portfolio-badge-current',
              }, tr('currentBadge')))
            }
            return badges
          }

          /**
           * Full card used by the current batch and the opened pending row.
           * @param card - decision row.
           * @param allowBack - whether a Back button precedes it.
           * @returns the card element.
           */
          function decisionCard(card, allowBack) {
            const isR3 = card.risk_class === 'R3'
            const pendingConfirm = confirm !== null && confirm.id === card.id
            return h('div', { key: card.id, className: 'dsh-portfolio-card' },
              allowBack
                ? h('div', { className: 'dsh-portfolio-detail-head' },
                  h('button', {
                    type: 'button',
                    className: 'dsh-portfolio-btn',
                    onClick: () => setOpenedId(null),
                  }, `← ${tr('back')}`))
                : null,
              h('div', { className: 'dsh-portfolio-card-meta' },
                ...cardBadges(card),
                h('span', { className: 'dsh-portfolio-project', title: projectName(card) }, projectName(card))),
              h('div', { className: 'dsh-portfolio-card-title' }, card.title ?? card.id),
              typeof card.question === 'string' && card.question !== ''
                ? h('div', { className: 'dsh-portfolio-card-question' }, card.question)
                : null,
              recommendationText(card) === ''
                ? null
                : h('div', { className: 'dsh-portfolio-rec' }, recommendationText(card)),
              h('div', { className: 'dsh-portfolio-options' }, ...optionButtons(card)),
              h('div', { className: 'dsh-portfolio-card-foot' },
                h('span', { className: 'dsh-portfolio-time' }, timeHint(card)),
                h('button', {
                  type: 'button',
                  className: 'dsh-portfolio-btn dsh-portfolio-btn-warn',
                  disabled: acting !== null,
                  onClick: () => void defer(card),
                }, acting === card.id ? tr('deferring') : tr('defer'))),
              isR3 && pendingConfirm
                ? h('div', { className: 'dsh-portfolio-confirm', role: 'alert' },
                  h('div', { className: 'dsh-portfolio-confirm-text' },
                    h('strong', null, tr('r3Title')),
                    tr('r3Body')),
                  h('div', { className: 'dsh-portfolio-confirm-actions' },
                    h('button', {
                      type: 'button',
                      className: 'dsh-portfolio-btn',
                      disabled: acting !== null,
                      onClick: () => setConfirm(null),
                    }, tr('cancel')),
                    h('button', {
                      type: 'button',
                      className: 'dsh-portfolio-btn dsh-portfolio-btn-outline',
                      disabled: acting !== null,
                      onClick: () => void decide(card, confirm.optionId, true),
                    }, tr('confirm'))))
                : null)
          }

          /** @returns the current-batch tab content. */
          function batchView() {
            if (snapshot.status === 'loading' && data === null) {
              return h('div', { className: 'dsh-portfolio-loading' }, tr('loading'))
            }
            if (today === null) {
              return h('div', { className: 'dsh-portfolio-empty' }, tr('batchUnavailable', {
                message: errors.today ?? errorSummary ?? tr('unknownError'),
              }))
            }
            if (batchCards.length === 0) {
              return h('div', { className: 'dsh-portfolio-empty' }, tr('emptyBatch'))
            }
            return h('div', { className: 'dsh-portfolio-grid' },
              ...batchCards.map(card => decisionCard(card, false)))
          }

          /** @returns the all-pending tab content. */
          function openView() {
            if (backlog === null) {
              return h('div', { className: 'dsh-portfolio-empty' }, tr('openUnavailable', {
                message: errors.backlog ?? errorSummary ?? tr('unknownError'),
              }))
            }
            if (openedId !== null) {
              const card = openCards.find(item => item.id === openedId)
              if (card !== undefined) return decisionCard(card, true)
            }
            if (openCards.length === 0) {
              return h('div', { className: 'dsh-portfolio-empty' }, tr('emptyOpen'))
            }
            return h('div', { className: 'dsh-portfolio-rows' },
              ...openCards.map(card => h('button', {
                key: card.id,
                type: 'button',
                className: 'dsh-portfolio-row',
                'aria-label': `${tr('openDetail')}: ${card.title}`,
                onClick: () => {
                  setActionError(null)
                  setOpenedId(card.id)
                },
              },
              h('span', { className: 'dsh-portfolio-row-main' },
                h('span', { className: 'dsh-portfolio-row-title' }, card.title ?? card.id),
                h('span', { className: 'dsh-portfolio-row-sub' },
                  `${projectName(card)} · ${card.priority ?? ''}/${card.risk_class ?? ''} · ${statusLabel(card)} · ${timeHint(card)}`)),
              h('span', { className: 'dsh-portfolio-row-side' },
                batchIds.has(card.id)
                  ? h('span', { className: 'dsh-portfolio-badge dsh-portfolio-badge-current' }, tr('currentBadge'))
                  : null,
                h('span', { className: 'dsh-portfolio-badge' }, '›')))))
          }

          /**
           * @param card - history decision row.
           * @returns the artifact rows (task/PR/commit/links).
           */
          function artifactRows(card) {
            const outcome = isRecord(card.outcome) ? card.outcome : null
            const artifacts = outcome !== null && isRecord(outcome.artifacts) ? outcome.artifacts : null
            if (artifacts === null) {
              return [h('div', { key: 'none', className: 'dsh-portfolio-section' }, tr('noArtifacts'))]
            }
            const rows = []
            for (const key of ['task', 'pr', 'commit']) {
              const value = artifacts[key]
              if (typeof value !== 'string' || value.trim() === '') continue
              rows.push(h('div', { key, className: 'dsh-portfolio-artifact' },
                h('span', { className: 'dsh-portfolio-artifact-key' }, tr(key)),
                h('span', { className: 'dsh-portfolio-artifact-value' }, value)))
            }
            if (Array.isArray(artifacts.links)) {
              artifacts.links.forEach((link, index) => {
                if (typeof link !== 'string' || link === '') return
                rows.push(h('div', { key: `link-${String(index)}`, className: 'dsh-portfolio-artifact' },
                  h('span', { className: 'dsh-portfolio-artifact-key' }, tr('links')),
                  /^https?:\/\//i.test(link)
                    ? h('a', {
                      className: 'dsh-portfolio-link',
                      href: link,
                      target: '_blank',
                      rel: 'noreferrer noopener',
                    }, link)
                    : h('span', { className: 'dsh-portfolio-artifact-value' }, link)))
              })
            }
            return rows.length === 0
              ? [h('div', { key: 'none', className: 'dsh-portfolio-section' }, tr('noArtifacts'))]
              : rows
          }

          /**
           * @param card - history decision row.
           * @returns the expanded history detail.
           */
          function historyDetail(card) {
            const outcome = isRecord(card.outcome) ? card.outcome : null
            const evidence = Array.isArray(card.evidence) ? card.evidence : []
            const decidedAt = isRecord(card.decided) && typeof card.decided.decided_at === 'string'
              ? card.decided.decided_at
              : null
            return h('div', { className: 'dsh-portfolio-history-body' },
              h('div', { className: 'dsh-portfolio-section' },
                h('div', { className: 'dsh-portfolio-section-title' }, tr('outcome')),
                h('div', null, outcome === null ? tr('noOutcome') : `${outcomeLabel(outcome)}${typeof outcome.evidence === 'string' && outcome.evidence !== '' ? ` · ${outcome.evidence}` : ''}`)),
              h('div', { className: 'dsh-portfolio-section' },
                h('div', { className: 'dsh-portfolio-section-title' }, tr('artifacts')),
                ...artifactRows(card)),
              h('div', { className: 'dsh-portfolio-section' },
                h('div', { className: 'dsh-portfolio-section-title' }, tr('evidence')),
                evidence.length === 0
                  ? h('div', null, tr('noEvidence'))
                  : h('ul', { className: 'dsh-portfolio-list' },
                    ...evidence.map((item, index) => h('li', { key: `evidence-${String(index)}` },
                      isRecord(item)
                        ? `${item.type ?? ''} · ${item.summary ?? ''} (${item.ref ?? ''})`
                        : String(item))))),
              h('div', { className: 'dsh-portfolio-section dsh-portfolio-time' },
                isRecord(card.decided) && typeof card.decided.decided_at === 'string'
                  ? tr('decidedAt', { time: formatTime(card.decided.decided_at, locale) })
                  : tr('updatedAt', { time: formatTime(card.updated_at, locale) })))
          }

          /** @returns the history tab content. */
          function historyView() {
            if (backlog === null) {
              return h('div', { className: 'dsh-portfolio-empty' }, tr('historyUnavailable', {
                message: errors.backlog ?? errorSummary ?? tr('unknownError'),
              }))
            }
            if (historyCards.length === 0) {
              return h('div', { className: 'dsh-portfolio-empty' }, tr('emptyHistory'))
            }
            return h('div', { className: 'dsh-portfolio-history' },
              ...historyCards.map(card => {
                const outcome = isRecord(card.outcome) ? card.outcome : null
                const decidedAt = isRecord(card.decided) && typeof card.decided.decided_at === 'string'
                  ? card.decided.decided_at
                  : card.updated_at
                const expanded = historyOpenId === card.id
                return h('div', { key: card.id, className: 'dsh-portfolio-history-item' },
                  h('button', {
                    type: 'button',
                    className: 'dsh-portfolio-history-row',
                    'aria-expanded': expanded,
                    onClick: () => setHistoryOpenId(expanded ? null : card.id),
                  },
                  h('span', { className: 'dsh-portfolio-history-title' },
                    h('span', null, card.title ?? card.id),
                    h('span', { className: 'dsh-portfolio-badge' }, statusLabel(card))),
                  h('span', { className: 'dsh-portfolio-history-sub' },
                    `${projectName(card)} · ${outcome !== null ? `${tr('outcome')}: ${outcomeLabel(outcome)}` : tr('noOutcome')} · ${formatTime(decidedAt, locale)}`)),
                  expanded ? historyDetail(card) : null)
              }))
          }

          /**
           * @param kind - pending input kind.
           * @returns its localized chip label.
           */
          function attentionKindLabel(kind) {
            if (kind === 'approval') return tr('attentionApproval')
            if (kind === 'question') return tr('attentionQuestion')
            return tr('attentionOther')
          }

          /**
           * Navigate to the waiting Session. This is the only navigation the
           * section performs; the Captain panel stays selected.
           * @param sessionId - Session to show.
           */
          function openSession(sessionId) {
            try {
              ctx.uiWorkspace.openSession(sessionId)
            } catch {
              // Keep the page usable when the navigation target vanished.
            }
          }

          /**
           * Resolve a readable title for one session: attention row first, then
           * the live DSH session list, then the id itself.
           * @param sessionId - Session identity.
           * @returns the display title.
           */
          function sessionTitleOf(sessionId) {
            const item = Array.isArray(attention.items)
              ? attention.items.find(row => row.sessionId === sessionId)
              : null
            if (item !== undefined && item !== null && typeof item.title === 'string' && item.title !== '') return item.title
            try {
              const snapshot = ctx.sessions.list.getSnapshot()
              const byId = isRecord(snapshot) && isRecord(snapshot.byId) ? snapshot.byId : {}
              const row = byId[sessionId]
              const title = isRecord(row) && typeof row.title === 'string' ? row.title.trim() : ''
              if (title !== '') return title
            } catch {
              // Fall through to the id.
            }
            return sessionId
          }

          /**
           * DSH session ids start with `session-`; everything else is treated as
           * a read-only Claude Code session.
           * @param sessionId - Session identity.
           * @returns `dsh` or `claude`.
           */
          function inferSource(sessionId) {
            return /^session-/.test(sessionId) ? 'dsh' : 'claude'
          }

          /**
           * Attach one session. L1 is the default; the form can ask for L2.
           * @param sessionId - Session identity.
           * @param autonomy - L1 or L2.
           * @param projectId - matched portfolio project, when known.
           * @param source - `dsh` or `claude`; inferred when omitted.
           */
          async function attachCustody(sessionId, autonomy, projectId, source) {
            const id = typeof sessionId === 'string' ? sessionId.trim() : ''
            if (id === '') return
            const resolvedSource = source === 'claude' || source === 'dsh' ? source : inferSource(id)
            setActionError(null)
            setCustodyBusy(id)
            try {
              const answer = await callHost({
                action: 'custody.attach',
                session_id: id,
                source: resolvedSource,
                autonomy: autonomy === 'L2' ? 'L2' : 'L1',
                project_id: typeof projectId === 'string' && projectId !== '' ? projectId : null,
              })
              if (answer !== null && typeof answer === 'object' && answer.ok === true) {
                setCustodyInput('')
                await load()
              } else {
                const message = isRecord(answer) && isRecord(answer.error)
                  ? answer.error.message
                  : tr('unknownError')
                setActionError(tr('custodyAttachFailed', { message }))
              }
            } catch (error) {
              setActionError(tr('custodyAttachFailed', { message: errorMessage(error) }))
            } finally {
              setCustodyBusy(null)
            }
          }

          /**
           * Update one custody policy.
           * @param sessionId - Session identity.
           * @param patch - `{autonomy?, notify?}`.
           */
          async function updateCustody(sessionId, patch) {
            setActionError(null)
            setCustodyBusy(sessionId)
            const payload = { action: 'custody.update', session_id: sessionId }
            if (patch !== null && typeof patch === 'object') {
              if (patch.autonomy !== undefined) payload.autonomy = patch.autonomy === 'L2' ? 'L2' : 'L1'
              if (patch.notify !== undefined) payload.notify = patch.notify === true
            }
            try {
              const answer = await callHost(payload)
              if (answer !== null && typeof answer === 'object' && answer.ok === true) {
                await load()
              } else {
                const message = isRecord(answer) && isRecord(answer.error)
                  ? answer.error.message
                  : tr('unknownError')
                setActionError(tr('custodyUpdateFailed', { message }))
              }
            } catch (error) {
              setActionError(tr('custodyUpdateFailed', { message: errorMessage(error) }))
            } finally {
              setCustodyBusy(null)
            }
          }

          /**
           * Release one custody entry.
           * @param sessionId - Session identity.
           */
          async function releaseCustody(sessionId) {
            setActionError(null)
            setCustodyBusy(sessionId)
            try {
              const answer = await callHost({ action: 'custody.release', session_id: sessionId })
              if (answer !== null && typeof answer === 'object' && answer.ok === true) {
                await load()
              } else {
                const message = isRecord(answer) && isRecord(answer.error)
                  ? answer.error.message
                  : tr('unknownError')
                setActionError(tr('custodyReleaseFailed', { message }))
              }
            } catch (error) {
              setActionError(tr('custodyReleaseFailed', { message: errorMessage(error) }))
            } finally {
              setCustodyBusy(null)
            }
          }

          /**
           * @param row - custody audit row.
           * @returns one readable log line.
           */
          function custodyActionLabel(row) {
            const action = row.action === 'answered'
              ? tr('custodyActionAnswered')
              : row.action === 'allowed'
                ? tr('custodyActionAllowed')
                : row.action === 'escalated'
                  ? tr('custodyActionEscalated')
                  : tr('custodyActionError')
            const kind = row.kind === 'approval'
              ? tr('custodyApproval')
              : row.kind === 'question' ? tr('custodyQuestion') : ''
            const time = formatTime(row.ts, locale)
            const reason = typeof row.reason === 'string' && row.reason !== '' ? ` · ${row.reason}` : ''
            return [time, kind, action].filter(part => part !== '').join(' · ') + reason
          }

          /**
           * @param entry - custody entry.
           * @returns one custody row.
           */
          function custodyRow(entry) {
            const id = entry.session_id
            const busy = custodyBusy === id
            const isClaude = entry.source === 'claude'
            const autonomy = entry.autonomy === 'L2' ? 'L2' : 'L1'
            const project = typeof entry.project_id === 'string' && entry.project_id !== ''
              ? entry.project_id
              : tr('custodyUnregistered')
            const sourceText = isClaude ? `${tr('custodySource')}: ${tr('custodySourceClaude')} · ` : ''
            return h('div', { key: id, className: 'dsh-portfolio-custody-row' },
              h('div', { className: 'dsh-portfolio-custody-main' },
                h('div', {
                  className: 'dsh-portfolio-custody-name',
                  title: sessionTitleOf(id),
                }, sessionTitleOf(id)),
                h('div', { className: 'dsh-portfolio-custody-meta' },
                  `${sourceText}${tr('custodyProject')}: ${project} · ${tr('updatedAt', { time: formatTime(entry.updated_at, locale) })}`)),
              h('select', {
                className: 'dsh-portfolio-select',
                value: autonomy,
                disabled: busy,
                'aria-label': tr('custodyAutonomy'),
                onChange: event => void updateCustody(id, { autonomy: event.target.value }),
              },
              h('option', { value: 'L1' }, isClaude ? tr('claudeL1') : tr('custodyL1')),
              h('option', { value: 'L2' }, isClaude ? tr('claudeL2') : tr('custodyL2'))),
              h('label', { className: 'dsh-portfolio-custody-notify' },
                h('input', {
                  type: 'checkbox',
                  checked: entry.notify !== false,
                  disabled: busy,
                  onChange: event => void updateCustody(id, { notify: event.target.checked }),
                }),
                tr('custodyNotify')),
              h('button', {
                type: 'button',
                className: 'dsh-portfolio-btn dsh-portfolio-btn-outline',
                disabled: busy,
                onClick: () => void releaseCustody(id),
              }, busy ? tr('custodyReleasing') : tr('custodyRelease')))
          }

          /** @returns the custody tab content. */
          function custodyView() {
            const canAttach = custodyInput.trim() !== '' && custodyBusy === null
            const inputSource = inferSource(custodyInput.trim())
            const inputClaude = inputSource === 'claude'
            return h('div', { className: 'dsh-portfolio-custody' },
              h('p', { className: 'dsh-portfolio-custody-hint' }, tr('custodyHint')),
              h('form', {
                className: 'dsh-portfolio-custody-form',
                onSubmit: event => {
                  event.preventDefault()
                  if (canAttach) void attachCustody(custodyInput, inputClaude ? 'L1' : custodyAutonomy, null, inputSource)
                },
              },
              h('input', {
                className: 'dsh-portfolio-input',
                value: custodyInput,
                placeholder: tr('custodySession'),
                'aria-label': tr('custodySession'),
                onChange: event => setCustodyInput(event.target.value),
              }),
              h('select', {
                className: 'dsh-portfolio-select',
                value: custodyAutonomy,
                'aria-label': tr('custodyAutonomy'),
                onChange: event => setCustodyAutonomy(event.target.value),
              },
              h('option', { value: 'L1' }, inputClaude ? tr('claudeL1') : tr('custodyL1')),
              h('option', { value: 'L2' }, inputClaude ? tr('claudeL2') : tr('custodyL2'))),
              h('button', {
                type: 'submit',
                className: 'dsh-portfolio-btn dsh-portfolio-btn-outline',
                disabled: !canAttach,
              }, custodyBusy === custodyInput.trim() ? tr('custodyAttaching') : tr('custodyAttach'))),
              inputClaude ? h('p', { className: 'dsh-portfolio-custody-hint' }, tr('claudeWritebackHint')) : null,
              custodyEntries.length === 0
                ? h('div', { className: 'dsh-portfolio-empty' }, tr('custodyEmpty'))
                : h('div', { className: 'dsh-portfolio-rows' }, ...custodyEntries.map(custodyRow)),
              h('div', { className: 'dsh-portfolio-custody-log' },
                h('div', { className: 'dsh-portfolio-section-title' }, tr('custodyLog')),
                custodyLog.length === 0
                  ? h('div', { className: 'dsh-portfolio-section' }, tr('custodyNoLog'))
                  : h('ul', { className: 'dsh-portfolio-list' },
                    ...custodyLog.slice(0, 10).map((row, index) => h('li', {
                      key: `${String(row.ts ?? '')}-${String(index)}`,
                    }, custodyActionLabel(row))))))
          }

          /**
           * @param event - active Claude event.
           * @returns its localized kind label.
           */
          function claudeKindLabel(event) {
            if (event.type === 'question') return tr('claudeQuestion')
            if (event.type === 'plan') return tr('claudePlan')
            if (event.type === 'permission') return tr('claudePermission')
            return tr('claudeNotification')
          }

          /**
           * @param event - active Claude event.
           * @returns one read-only inbox row.
           */
          function claudeEventRow(event) {
            const sessionId = event.session_id
            const entry = custodyById.get(sessionId)
            const project = projectForPath(event.cwd, projectList)
            const title = baseName(event.cwd) || (project.projectName ?? '') || sessionId
            const questions = Array.isArray(event.questions) ? event.questions : []
            const detail = event.type === 'question' && questions.length > 0
              ? questions.map(question => (typeof question.question === 'string' ? question.question : ''))
                .filter(Boolean).join(' · ')
              : event.type === 'plan' && typeof event.plan === 'string'
                ? event.plan.slice(0, 300)
                : typeof event.message === 'string' ? event.message : ''
            const options = event.type === 'question'
              ? questions
                .flatMap(question => (Array.isArray(question.options)
                  ? question.options.map(option => (typeof option.label === 'string' ? option.label : ''))
                  : []))
                .filter(Boolean)
                .slice(0, 8)
              : []
            const busy = custodyBusy === sessionId
            const timestamp = Number.isFinite(event.ts) ? new Date(event.ts).toISOString() : ''
            return h('div', { key: event.id, className: 'dsh-portfolio-claude-row' },
              h('div', { className: 'dsh-portfolio-claude-main' },
                h('div', { className: 'dsh-portfolio-claude-head' },
                  h('span', {
                    className: `dsh-portfolio-badge dsh-portfolio-claude-${String(event.type)}`,
                  }, claudeKindLabel(event)),
                  timestamp === ''
                    ? null
                    : h('span', { className: 'dsh-portfolio-claude-time' }, formatTime(timestamp, locale))),
                h('div', { className: 'dsh-portfolio-claude-title' }, title),
                detail === '' ? null : h('div', { className: 'dsh-portfolio-claude-detail' }, detail),
                options.length === 0
                  ? null
                  : h('div', { className: 'dsh-portfolio-claude-options' },
                    tr('claudeOptions', { options: options.join(' / ') })),
                h('div', { className: 'dsh-portfolio-claude-meta' },
                  `${sessionId}${project.projectName !== null ? ` · ${project.projectName}` : ''}`)),
              h('div', { className: 'dsh-portfolio-claude-actions' },
                entry !== undefined
                  ? h('span', { className: 'dsh-portfolio-badge' },
                    entry.autonomy === 'L2' ? tr('claudeL2') : tr('claudeL1'))
                  : h('button', {
                    type: 'button',
                    className: 'dsh-portfolio-btn dsh-portfolio-btn-outline',
                    disabled: busy,
                    onClick: () => void attachCustody(sessionId, 'L1', project.projectId, 'claude'),
                  }, busy ? tr('custodyAttaching') : tr('claudeAttach'))))
          }

          /** @returns the read-only Claude Code tab content. */
          function claudeView() {
            if (claudeError !== null) {
              return h('div', { className: 'dsh-portfolio-empty' },
                tr('claudeError', { message: claudeError }))
            }
            return h('div', { className: 'dsh-portfolio-claude' },
              h('p', { className: 'dsh-portfolio-claude-hint' }, tr('claudeHint')),
              claudeEvents.length === 0
                ? h('div', { className: 'dsh-portfolio-empty' }, tr('claudeEmpty'))
                : h('div', { className: 'dsh-portfolio-claude-list' },
                  ...claudeEvents.map(claudeEventRow)))
          }

          /**
           * @param item - attention row.
           * @returns the row with kind chip, project/workspace, time and action.
           */
          function attentionRow(item) {
            const matched = typeof item.projectName === 'string' && item.projectName !== ''
            const projectText = matched ? item.projectName : tr('attentionUnregistered')
            const workspaceText = !matched && typeof item.workspaceTitle === 'string' && item.workspaceTitle !== ''
              ? ` · ${item.workspaceTitle}`
              : ''
            const timeText = Number.isFinite(item.updatedAt) && item.updatedAt > 0
              ? ` · ${tr('updatedAt', { time: formatTime(new Date(item.updatedAt).toISOString(), locale) })}`
              : ''
            const custodyEntry = custodyById.get(item.sessionId)
            const busy = custodyBusy === item.sessionId
            return h('li', { key: item.sessionId, className: 'dsh-portfolio-attention-row' },
              h('span', {
                className: `dsh-portfolio-badge dsh-portfolio-attention-kind dsh-portfolio-attention-${item.kind}`,
              }, attentionKindLabel(item.kind)),
              custodyEntry !== undefined
                ? h('span', { className: 'dsh-portfolio-badge' },
                  custodyEntry.source === 'claude'
                    ? (custodyEntry.autonomy === 'L2' ? tr('claudeL2') : tr('claudeL1'))
                    : `${tr('custodyAttached')} · ${custodyEntry.autonomy}`)
                : null,
              h('span', { className: 'dsh-portfolio-attention-main' },
                h('span', {
                  className: 'dsh-portfolio-attention-name',
                  title: typeof item.title === 'string' ? item.title : undefined,
                }, typeof item.title === 'string' && item.title !== '' ? item.title : tr('attentionUntitled')),
                h('span', { className: 'dsh-portfolio-attention-meta' },
                  `${projectText}${workspaceText}${timeText}`)),
              custodyEntry === undefined
                ? h('button', {
                  type: 'button',
                  className: 'dsh-portfolio-btn dsh-portfolio-btn-outline dsh-portfolio-attention-open',
                  disabled: busy,
                  onClick: () => void attachCustody(item.sessionId, 'L1', item.projectId),
                }, busy ? tr('custodyAttaching') : tr('custodyAttach'))
                : null,
              h('button', {
                type: 'button',
                className: 'dsh-portfolio-btn dsh-portfolio-btn-outline dsh-portfolio-attention-open',
                onClick: () => openSession(item.sessionId),
              }, tr('attentionOpen')))
          }

          /** @returns the "sessions waiting for you" section. */
          function attentionView() {
            const items = Array.isArray(attention.items) ? attention.items : []
            const count = items.length
            return h('section', {
              className: 'dsh-portfolio-attention',
              'aria-labelledby': 'dsh-portfolio-attention-title',
            },
            h('div', { className: 'dsh-portfolio-attention-head' },
              h('h2', {
                className: 'dsh-portfolio-attention-title',
                id: 'dsh-portfolio-attention-title',
              }, tr('attentionTitle')),
              count > 0 ? h('span', { className: 'dsh-portfolio-badge' }, String(count)) : null,
              attention.status === 'error'
                ? h('button', {
                  type: 'button',
                  className: 'dsh-portfolio-btn dsh-portfolio-btn-outline',
                  onClick: () => attentionStore.refresh(),
                }, tr('retry'))
                : null),
            attention.status === 'error'
              ? h('p', { className: 'dsh-portfolio-attention-error', role: 'alert' }, tr('attentionError'))
              : null,
            attention.status === 'loading' && count === 0
              ? h('p', { className: 'dsh-portfolio-attention-note' }, tr('attentionLoading'))
              : null,
            attention.status === 'ready' && count === 0
              ? h('p', { className: 'dsh-portfolio-attention-note' }, tr('attentionEmpty'))
              : null,
            count > 0
              ? h('ul', { className: 'dsh-portfolio-attention-list' }, ...items.map(attentionRow))
              : null)
          }

          /** @param key - tab id. @returns its label. */
          function tabLabel(key) {
            if (key === 'batch') return tr('tabBatch', { count: batchCards.length })
            if (key === 'open') return tr('tabOpen', { count: pendingCount })
            if (key === 'claude') return tr('tabClaude', { count: claudeEvents.length })
            if (key === 'custody') return tr('tabCustody', { count: custodyEntries.length })
            return tr('tabHistory')
          }

          /**
           * Arrow-key tab navigation inside the tablist.
           * @param event - keyboard event.
           */
          function onTabKeyDown(event) {
            if (event.key !== 'ArrowLeft' && event.key !== 'ArrowRight') return
            event.preventDefault()
            const order = ['batch', 'open', 'history', 'claude', 'custody']
            const index = order.indexOf(tab)
            const next = order[(index + (event.key === 'ArrowRight' ? 1 : order.length - 1)) % order.length]
            setTab(next)
            const target = event.currentTarget.querySelector(`[data-tab="${next}"]`)
            if (target instanceof HTMLElement) target.focus()
          }

          const nowText = lastLoadedAt === null
            ? ''
            : tr('refreshedAt', { time: formatTime(new Date(lastLoadedAt).toISOString(), locale) })
          const dateText = today !== null && typeof today.date === 'string' ? today.date : ''
          const subtitle = [dateText, nowText].filter(part => part !== '').join(' · ')
          const stats = [
            { key: 'pending', label: tr('statPending'), value: backlog === null ? '—' : pendingCount },
            { key: 'decided', label: tr('statDecided'), value: backlog === null ? '—' : historyCount },
            { key: 'due', label: tr('statDue'), value: dueCount === null ? '—' : dueCount },
            { key: 'batch', label: tr('statBatch'), value: today === null ? '—' : batchCards.length },
          ]
          const body = tab === 'batch'
            ? batchView()
            : tab === 'open'
              ? openView()
              : tab === 'history'
                ? historyView()
                : tab === 'claude' ? claudeView() : custodyView()

          return h('div', { className: 'dsh-portfolio-page' },
            h('style', null, STYLES),
            h('div', { className: 'dsh-portfolio-inner' },
              h('header', { className: 'dsh-portfolio-head' },
                h('div', { className: 'dsh-portfolio-head-main' },
                  h('p', { className: 'dsh-portfolio-eyebrow' }, tr('eyebrow')),
                  h('h1', { className: 'dsh-portfolio-title' }, tr('pageTitle')),
                  subtitle === '' ? null : h('p', { className: 'dsh-portfolio-sub' }, subtitle)),
                h('div', { className: 'dsh-portfolio-head-actions' },
                  h('button', {
                    type: 'button',
                    className: 'dsh-portfolio-btn dsh-portfolio-btn-outline',
                    onClick: () => void load(),
                    title: tr('help'),
                  }, tr('refresh')))),
              h('section', { className: 'dsh-portfolio-stats', 'aria-label': tr('pageTitle') },
                ...stats.map(stat => h('div', { key: stat.key, className: 'dsh-portfolio-stat' },
                  h('div', { className: 'dsh-portfolio-stat-label' }, stat.label),
                  h('div', { className: 'dsh-portfolio-stat-value' }, String(stat.value))))),
              attentionView(),
              snapshot.status === 'error'
                ? h('div', { className: 'dsh-portfolio-error', role: 'alert' },
                  h('span', { className: 'dsh-portfolio-error-text' },
                    tr('errorSummary', { message: errorSummary ?? tr('unknownError') })),
                  h('button', {
                    type: 'button',
                    className: 'dsh-portfolio-btn dsh-portfolio-btn-outline',
                    onClick: () => void load(),
                  }, tr('retry')))
                : null,
              actionError === null
                ? null
                : h('div', { className: 'dsh-portfolio-error', role: 'alert' }, actionError),
              h('div', {
                className: 'dsh-portfolio-tabs',
                role: 'tablist',
                'aria-label': tr('tabsLabel'),
                onKeyDown: onTabKeyDown,
              },
              ...['batch', 'open', 'history', 'claude', 'custody'].map(key => h('button', {
                key,
                type: 'button',
                role: 'tab',
                'data-tab': key,
                'aria-selected': tab === key,
                tabIndex: tab === key ? 0 : -1,
                className: 'dsh-portfolio-tab',
                onClick: () => {
                  setTab(key)
                  setActionError(null)
                },
              }, tabLabel(key)))),
              h('div', {
                role: 'tabpanel',
                'aria-label': tabLabel(tab),
              }, body)))
        }

        /**
         * The sidebar entry's glyph. The sidebar owns the row button, label, and
         * selected state; this component only returns a currentColor SVG and a
         * small pending dot fed by the root attention store.
         * @param props - `{ size, active }` from `sidebar.panellist`.
         * @returns the glyph.
         */
        function SidebarIcon({ size = 18 }) {
          const attention = React.useSyncExternalStore(attentionStore.subscribe, attentionStore.getSnapshot)
          const pending = Array.isArray(attention.items) ? attention.items.length : 0
          return h('svg', {
            width: size,
            height: size,
            viewBox: '0 0 20 20',
            fill: 'none',
            'aria-hidden': 'true',
            focusable: 'false',
          },
          h('path', {
            d: 'M3.5 5.25h13M3.5 10h8.5M3.5 14.75h5.5',
            stroke: 'currentColor',
            strokeWidth: 1.6,
            strokeLinecap: 'round',
          }),
          h('circle', {
            cx: 14.4,
            cy: 13.6,
            r: 2.6,
            stroke: 'currentColor',
            strokeWidth: 1.4,
          }),
          h('path', {
            d: 'M14.4 12.3v1.5l1 .6',
            stroke: 'currentColor',
            strokeWidth: 1.3,
            strokeLinecap: 'round',
            strokeLinejoin: 'round',
          }),
          pending > 0
            ? h('circle', {
              cx: 16.5,
              cy: 3.5,
              r: 3.1,
              fill: 'var(--dsw-alias-state-error-primary)',
            })
            : null)
        }

        ctx.slots.inject('sidebar.panellist', () => ctx.slots.register({
          name: 'sidebar.panellist',
          id: PANEL_ID,
          order: 5,
          label: () => t('panel'),
          locale: NS,
        }, SidebarIcon))

        ctx.slots.inject('main', () => ctx.slots.register({
          name: 'main',
          key: PANEL_ID,
          locale: NS,
        }, PortfolioPage))
      },
      // Pure helpers exposed for the Node unit test; the module loader ignores
      // extra keys on the plugin object.
      __internals: {
        collectSessionCandidates,
        assembleAttention,
        attentionItemOf,
        projectForPath,
        highestPendingKind,
        ATTENTION_LIMIT,
      },
    }
  },
})
