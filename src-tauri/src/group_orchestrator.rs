use crate::storage::{AccountKey, GroupReplyStatus};
use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommanderWorker {
  pub key: AccountKey,
  pub slot: String,
  pub alias: String,
  pub provider_short: String,
  pub display_tag: String,
  pub role: Option<String>,
  /// 登录邮箱（账号改名前 alias 往往就是邮箱）。指挥官按旧名 @邮箱 时靠它匹配。
  pub email: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommanderDispatch {
  pub target_member: AccountKey,
  pub target_slot: String,
  pub target_alias: String,
  pub target_display_tag: String,
  pub instruction: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommanderPlan {
  Dispatch {
    summary: String,
    tasks: Vec<CommanderDispatch>,
  },
  FinalAnswer(String),
}

#[derive(Debug, Deserialize)]
struct DispatchEnvelope {
  #[serde(default)]
  summary: Option<String>,
  tasks: Vec<DispatchItem>,
}

#[derive(Debug, Deserialize)]
struct DispatchItem {
  #[serde(default, alias = "target", alias = "name")]
  member: String,
  #[serde(default, alias = "instruction", alias = "prompt")]
  task: String,
}

const MAX_DISPATCHES_PER_ROUND: usize = 12;

pub fn slot_label(index: usize) -> String {
  if index < 26 {
    ((b'A' + index as u8) as char).to_string()
  } else {
    format!("M{}", index + 1)
  }
}

pub fn build_commander_system_instruction(
  round: u8,
  max_rounds: u8,
  user_goal: &str,
  workers: &[CommanderWorker],
  is_hark: bool,
) -> String {
  let goal_trim = user_goal.trim();
  if workers.is_empty() {
    return goal_trim.to_string();
  }

  let first_slot = workers[0].slot.as_str();
  if is_hark {
    let example_lines = if workers.len() >= 2 {
      let second_slot = workers[1].slot.as_str();
      format!(
        "@{first_slot}: 给协作者{first_slot}的具体分工内容与产出要求\n@{second_slot}: 给协作者{second_slot}的具体分工内容与产出要求"
      )
    } else {
      format!("@{first_slot}: 给协作者{first_slot}的具体分工内容与产出要求")
    };
    let roster = workers
      .iter()
      .map(|w| match w.role.as_deref().map(str::trim).filter(|r| !r.is_empty()) {
        Some(r) => format!("- 协作者{}（擅长：{}）", w.slot, r),
        None => format!("- 协作者{}", w.slot),
      })
      .collect::<Vec<_>>()
      .join("\n");

    let multi_example = if workers.len() >= 2 {
      format!(
        "\n@{first_slot} @{second}: 两人共同完成同一项任务时，可以在同一行同时点名多人",
        second = workers[1].slot
      )
    } else {
      String::new()
    };
    return format!(
      "请帮我先把下面这个需求拆解成可并行推进的分工任务，分别交给我身边的同事去完成：\n\n需求：{goal_trim}\n\n可协助的同事：\n{roster}\n\n请按以下要求整理分工：\n1. 这一步只需要你拆解任务并分配给他们，不要代替他们直接把全部成品写出来。\n2. 每条任务必须以 @点名 开头，逐行写出每个人的具体任务与产出要求；没有被 @ 到的同事不会收到任务，所以不要只写名字不加 @，也不要把分工写成散文段落。格式如下：\n{example_lines}{multi_example}\n3. 仅当用户只是纯打招呼（例如「你好」）而没有任何实际需求时，才直接简短回复。"
    );
  }

  let worker_tag = |w: &CommanderWorker| -> String {
    let tag = w.display_tag.trim().trim_start_matches('@');
    if !tag.is_empty() {
      return tag.to_string();
    }
    let alias = w.alias.trim();
    if !alias.is_empty() {
      alias.to_string()
    } else {
      w.provider_short.trim().to_string()
    }
  };

  let first_tag = worker_tag(&workers[0]);
  let example_lines = if workers.len() >= 2 {
    let second_tag = worker_tag(&workers[1]);
    format!(
      "@{first_tag}: 给 {first_tag} 的具体分工内容与产出要求\n@{second_tag}: 给 {second_tag} 的具体分工内容与产出要求"
    )
  } else {
    format!("@{first_tag}: 给 {first_tag} 的具体分工内容与产出要求")
  };

  let roster = workers
    .iter()
    .map(|w| {
      let tag = worker_tag(w);
      match w.role.as_deref().map(str::trim).filter(|r| !r.is_empty()) {
        Some(r) => format!("- @{tag}（分工：{r}）"),
        None => format!("- @{tag}"),
      }
    })
    .collect::<Vec<_>>()
    .join("\n");

  let multi_example = if workers.len() >= 2 {
    let second_tag = worker_tag(&workers[1]);
    format!(
      "\n@{first_tag} @{second_tag}: 两人共同完成同一项任务时，可以在同一行同时 @ 多位成员，他们会各自收到这条任务\n@全体成员: 需要所有成员都做同一件事时，用这一行广播给全员"
    )
  } else {
    "\n@全体成员: 需要所有成员都做同一件事时，用这一行广播给全员".to_string()
  };

  format!(
    "请担任本次协作的任务统筹（第 {round}/{max_rounds} 轮），根据下方目标为团队成员拆解并分配并行子任务。\n\n用户目标：\n{goal_trim}\n\n可分配的协作者：\n{roster}\n\n执行规则：\n1. 这一步请重点做好拆解与分工，不要代替协作者直接把最终成品全部写完。\n2. 每条任务必须以 @成员名 开头点名（请原样保留 @ 后的完整成员标识，不要改用 A/B 等字母代号）；没有被 @ 到的成员不会收到任务、不知道该回答，所以不要只写名字不加 @，也不要把分工写成散文段落。格式如下：\n{example_lines}{multi_example}\n3. 只要有实质任务，就必须至少 @ 一位成员派活。仅当用户只是纯打招呼（例如「你好」）而没有任何实质任务时，才直接简短回复。"
  )
}

pub fn build_worker_task_instruction(
  _commander_alias: &str,
  target_label: &str,
  user_goal: &str,
  subtask: &str,
  is_hark: bool,
) -> String {
  let goal_clip: String = user_goal.trim().chars().take(1200).collect();
  let task_clip: String = subtask.trim().chars().take(3000).collect();
  let label = target_label.trim().trim_start_matches('@');
  if is_hark {
    format!(
      "@{label}，这部分任务派给你了，请直接执行并回复。\n\n整体需求：\n{goal_clip}\n\n请你重点完成下面这一部分任务：\n{task_clip}\n\n请直接输出完整、清晰的结果。"
    )
  } else {
    format!(
      "@{label}，指挥官已派活给你，请直接执行并回复。\n\n整体目标：\n{goal_clip}\n\n你负责的专项子任务：\n{task_clip}\n\n请专注完成你的子任务并给出清晰、完整的结果。"
    )
  }
}

/// 指挥官回复解析不出任何派活时的兜底：把用户原始目标广播给全部有效成员
/// 并行执行，避免整场停住、没人回答、讨论不开始。
pub fn build_fallback_broadcast_tasks(
  workers: &[CommanderWorker],
  user_goal: &str,
) -> Vec<CommanderDispatch> {
  let goal = user_goal.trim();
  workers
    .iter()
    .map(|w| CommanderDispatch {
      target_member: w.key.clone(),
      target_slot: w.slot.clone(),
      target_alias: w.alias.clone(),
      target_display_tag: w.display_tag.clone(),
      instruction: format!(
        "@全体成员 共同任务：请从你自己的角度完整完成下面这个目标，给出清晰、完整的结果，后续还会互相讨论。\n\n{goal}"
      ),
    })
    .collect()
}


/// 把成员未回复的技术原因翻译成群里能看懂的大白话，禁止静默失败。
pub fn plain_member_failure_reason(
  status: &GroupReplyStatus,
  error: Option<&str>,
  content_empty: bool,
) -> String {
  let err = error.unwrap_or("").trim();
  match status {
    GroupReplyStatus::NeedsAuth => {
      "登录已失效，请重新登录这个账号后再试".to_string()
    }
    GroupReplyStatus::WaitingApproval => {
      "等待审批确认，请在该成员的回复卡片上点批准后继续".to_string()
    }
    GroupReplyStatus::Done if content_empty => "回复为空（服务器返回了空内容）".to_string(),
    GroupReplyStatus::Queued | GroupReplyStatus::Sending | GroupReplyStatus::Streaming => {
      "会话忙或尚未启动，等待后仍未开始回复".to_string()
    }
    _ => {
      if err.contains("排队等该账号上一轮结束超时") {
        "排队等该账号上一轮结束超时（该账号一直忙，本次未发送）".to_string()
      } else if err.contains("startup_not_ready") {
        "服务器未就绪，自动重试后仍失败".to_string()
      } else if err.contains("已手动停止") {
        "已被手动停止".to_string()
      } else if err.contains("超时") || err.to_ascii_lowercase().contains("timeout") {
        "回复超时（等太久没等到完整回复）".to_string()
      } else if err.contains("登录") || err.contains("Cookie") || err.contains("凭据") {
        format!("登录态异常：{}", err.chars().take(120).collect::<String>())
      } else if err.is_empty() {
        "发送失败，服务器没有返回回复".to_string()
      } else {
        format!("发送失败：{}", err.chars().take(160).collect::<String>())
      }
    }
  }
}

/// 是否值得自动催答一次：登录失效/等待审批/手动停止催了也没用，不催；
/// 超时、空回复、发送失败、服务器未就绪则催一次。
pub fn should_nudge_member(
  status: &GroupReplyStatus,
  error: Option<&str>,
  content_empty: bool,
) -> bool {
  match status {
    GroupReplyStatus::NeedsAuth | GroupReplyStatus::WaitingApproval => false,
    GroupReplyStatus::Done => content_empty,
    GroupReplyStatus::Queued
    | GroupReplyStatus::Sending
    | GroupReplyStatus::Streaming => true,
    GroupReplyStatus::Error => {
      !error.unwrap_or("").contains("已手动停止")
    }
  }
}

/// 指挥官模式下用户消息的路由判定。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommanderRouting {
  /// 走指挥官流水线（拆解派活 + 讨论 + 汇总）。
  Pipeline,
  /// 手动直达指定成员，不走指挥官派活（需在群里明示）。
  ManualDirect,
  /// 非指挥官模式，不适用。
  NotCommander,
}

/// 判定指挥官模式路由：无显式目标、或显式目标只有指挥官本人
/// （@指挥官 / 目标 chips 只选了指挥官）时照常走流水线——否则指挥官
/// 只收到普通消息、回复里文本 @ 其他 AI，成员根本收不到派发。
/// 显式目标包含其他成员、@全体或自动选号渠道时维持手动直达。
/// 正文 @ 优先于 chips（与 resolve_group_dispatch_targets_locked 一致）。
pub fn classify_commander_routing(
  is_commander_mode: bool,
  mention_all: bool,
  mentioned: &[AccountKey],
  chip_targets: &[AccountKey],
  has_auto_channels: bool,
  commander_key: Option<&AccountKey>,
) -> CommanderRouting {
  if !is_commander_mode {
    return CommanderRouting::NotCommander;
  }
  if mention_all || has_auto_channels {
    return CommanderRouting::ManualDirect;
  }
  let explicit: &[AccountKey] = if mentioned.is_empty() {
    chip_targets
  } else {
    mentioned
  };
  if explicit.is_empty() {
    return CommanderRouting::Pipeline;
  }
  match commander_key {
    Some(cmd) if explicit.iter().all(|k| k == cmd) => CommanderRouting::Pipeline,
    _ => CommanderRouting::ManualDirect,
  }
}

/// 残留气泡僵死判定：Queued/Sending/Streaming 且创建超过 10 分钟。
/// 气泡没有 updated_at 字段，用 created_at_ms（派发时刻）作代理；
/// 成员单轮硬超时本就 ≤10 分钟量级，超过即视为僵死需回收。
pub fn is_stale_pending_bubble(
  status: &GroupReplyStatus,
  created_at_ms: u64,
  now_ms: u64,
) -> bool {
  matches!(
    status,
    GroupReplyStatus::Queued | GroupReplyStatus::Sending | GroupReplyStatus::Streaming
  ) && created_at_ms > 0
    && now_ms.saturating_sub(created_at_ms) > 10 * 60 * 1000
}

/// 检测指挥官回复里 @ 了但没匹配上任何成员的提及（旧名/同名无法消歧/
/// 被排除成员）。返回去重后的提及原文（不含 @），供群里提示未派发。
/// @全体成员/@all、能匹配上成员（含邮箱旧名）的提及不报；
/// 邮箱地址正文（foo@bar.com）不当提及。
pub fn find_unmatched_commander_mentions(
  reply: &str,
  workers: &[CommanderWorker],
  commander_key: &AccountKey,
) -> Vec<String> {
  const DELIMS: &[char] = &[
    ' ', '\t', '\n', '\r', '：', ':', '，', ',', '。', '；', ';', '、', '）', ')', '】',
    '」', '』', '"', '\'', '“', '”', '！', '!', '？', '?', '…', '*', '`', '#',
  ];
  let mut unmatched: Vec<String> = Vec::new();
  let chars: Vec<(usize, char)> = reply.char_indices().collect();
  let mut i = 0usize;
  while i < chars.len() {
    let (idx, ch) = chars[i];
    i += 1;
    if ch != '@' {
      continue;
    }
    // 邮箱正文 foo@bar.com：@ 前是字母数字不当提及
    if idx > 0
      && reply[..idx]
        .chars()
        .next_back()
        .is_some_and(|prev| prev.is_ascii_alphanumeric())
    {
      continue;
    }
    let after = &reply[idx + 1..];
    let candidate: String = if let Some(rest) = after.strip_prefix('「').or_else(|| after.strip_prefix('『')) {
      let close = if after.starts_with('「') { '」' } else { '』' };
      match rest.find(close) {
        Some(end) => rest[..end].trim().to_string(),
        None => continue,
      }
    } else {
      let mut token = String::new();
      let mut paren_depth = 0i32;
      for c in after.chars() {
        if c == '（' || c == '(' {
          paren_depth += 1;
          token.push(c);
          continue;
        }
        if (c == '）' || c == ')') && paren_depth > 0 {
          paren_depth -= 1;
          token.push(c);
          if paren_depth == 0 {
            break;
          }
          continue;
        }
        if paren_depth == 0 && (DELIMS.contains(&c) || c == '@') {
          break;
        }
        token.push(c);
        if token.chars().count() > 80 {
          break;
        }
      }
      token
        .trim()
        .trim_end_matches(['.', '。', '，', ',', '；', ';'])
        .to_string()
    };
    if candidate.is_empty() || candidate.chars().count() > 80 {
      continue;
    }
    if candidate == "全体成员"
      || candidate == "全体"
      || candidate == "所有人"
      || candidate.eq_ignore_ascii_case("all")
    {
      continue;
    }
    let with_at = format!("@{candidate}");
    if match_worker(&with_at, workers, commander_key, false).is_some() {
      continue;
    }
    if !unmatched.iter().any(|u| u.eq_ignore_ascii_case(&candidate)) {
      unmatched.push(candidate);
    }
  }
  unmatched
}

/// 催答指令：明确 @ 到本人、复述原任务。原请求可能已被服务器接受时
/// 要求成员先确认、不要重复执行同一任务，避免答两遍。
pub fn build_nudge_instruction(
  target_label: &str,
  original_instruction: &str,
  submission_unconfirmed: bool,
) -> String {
  let label = target_label.trim().trim_start_matches('@');
  let task_clip: String = original_instruction.trim().chars().take(3000).collect();
  let dedup = if submission_unconfirmed {
    "\n注意：上一条请求可能已经送达。如果你已经在处理或已经回复过，请不要重复执行，只需把结果再发一次；如果还没开始，请现在直接完成。"
  } else {
    ""
  };
  format!(
    "@{label}，你还没回复指挥官派给你的任务，请现在直接回答，不要只确认收到。{dedup}\n\n原任务如下：\n{task_clip}"
  )
}

pub fn build_commander_synthesis_instruction(
  round: u8,
  max_rounds: u8,
  user_goal: &str,
  results: &[(String, String, Result<String, String>)],
  discussion: &[(String, String)],
  is_hark: bool,
) -> String {
  let goal_clip: String = user_goal.trim().chars().take(1000).collect();
  let mut parts = Vec::with_capacity(results.len());
  for (slot, label, res) in results {
    let header = if is_hark {
      format!("### 协作者{slot} 提交的内容")
    } else {
      let clean_label = label.trim().trim_start_matches('@');
      if clean_label.is_empty() {
        format!("### 协作者 @{slot} 产出")
      } else {
        format!("### @{clean_label} 产出")
      }
    };
    match res {
      Ok(txt) => {
        let body: String = txt.trim().chars().take(2800).collect();
        parts.push(format!("{header}\n{body}"));
      }
      Err(err) => {
        parts.push(format!("{header}\n[执行失败: {err}]"));
      }
    }
  }
  let joined = parts.join("\n\n");
  let discussion_block = if discussion.is_empty() {
    String::new()
  } else {
    let transcript = truncate_discussion_transcript(discussion, 6000);
    if is_hark {
      format!("\n\n各位同事刚才互相讨论的记录如下（请留意其中的分歧与已达成的共识）：\n{transcript}")
    } else {
      format!("\n\n成员自由讨论记录（汇总时请体现其中的共识与分歧点，分歧未决的要说明取舍理由）：\n{transcript}")
    }
  };

  if is_hark {
    let round_hint = if round < max_rounds {
      "如果以上内容已经足以回应需求，请直接为我整合成最终完整的成品答案（此时不要再写 `@A:` 分配行）；只有当某位同事执行失败或仍缺关键信息时，才用 `@A: 补充任务` 格式单独追补一句。"
    } else {
      "请直接综合以上各位同事提交的内容，为我整理输出最终完整的成品答案（不要再写 `@A:` 分配行）。"
    };
    return format!(
      "原始需求：\n{goal_clip}\n\n各位协作者提交的内容如下：\n{joined}{discussion_block}\n\n{round_hint}"
    );
  }

  let first_example = results
    .first()
    .map(|(_, lbl, _)| lbl.trim().trim_start_matches('@'))
    .filter(|s| !s.is_empty())
    .unwrap_or("成员名");
  let round_hint = if round < max_rounds {
    format!(
      "当前为第 {round}/{max_rounds} 轮结果验收：若结果已齐备，请直接整合输出最终完整答案（不要再写 `@{first_example}:` 分配行）；仅当某位协作者执行失败或仍缺关键信息时，才用 `@{first_example}: 补充任务` 格式继续追派。"
    )
  } else {
    format!(
      "已达本轮协作上限（第 {round}/{max_rounds} 轮），请直接综合以上成员产出，向用户给出最终完整结论（不要再写 `@{first_example}:` 分配行）。"
    )
  };
  format!(
    "用户目标：\n{goal_clip}\n\n各协作者回传结果：\n{joined}{discussion_block}\n\n{round_hint}"
  )
}

/// 把讨论发言拼成带发言人标识的记录，超长时保留最近发言并标注截断，
/// 避免讨论上下文撑爆单个成员的上下文窗口。
pub fn truncate_discussion_transcript(entries: &[(String, String)], max_chars: usize) -> String {
  let rendered: Vec<String> = entries
    .iter()
    .map(|(speaker, content)| {
      let body: String = content.trim().chars().take(2000).collect();
      format!("【{speaker}】{body}")
    })
    .collect();
  let total: usize = rendered.iter().map(|line| line.chars().count() + 2).sum();
  if total <= max_chars {
    return rendered.join("\n\n");
  }
  let mut kept: Vec<String> = Vec::new();
  let mut used = 0usize;
  for line in rendered.iter().rev() {
    let len = line.chars().count() + 2;
    if used + len > max_chars && !kept.is_empty() {
      break;
    }
    used += len;
    kept.push(line.clone());
  }
  kept.reverse();
  format!("（更早的讨论发言已截断，仅保留最近 {} 条）\n\n{}", kept.len(), kept.join("\n\n"))
}

/// 自由讨论阶段发给某位成员的指令：带上其他成员的初步结果与此前讨论发言，
/// 鼓励反驳/补充/追问。推进由系统按轮次驱动，不依赖成员自觉 @。
#[allow(clippy::too_many_arguments)]
pub fn build_discussion_instruction(
  user_goal: &str,
  self_label: &str,
  worker_results: &[(String, String, Result<String, String>)],
  discussion: &[(String, String)],
  discussion_round: u8,
  total_discussion_rounds: u8,
  is_hark: bool,
) -> String {
  let goal_clip: String = user_goal.trim().chars().take(1000).collect();
  let mut parts = Vec::with_capacity(worker_results.len());
  for (slot, label, res) in worker_results {
    let header = if is_hark {
      format!("### 协作者{slot} 的初步结果")
    } else {
      let clean_label = label.trim().trim_start_matches('@');
      if clean_label.is_empty() {
        format!("### 协作者 @{slot} 的初步结果")
      } else {
        format!("### @{clean_label} 的初步结果")
      }
    };
    match res {
      Ok(txt) => {
        let body: String = txt.trim().chars().take(1500).collect();
        parts.push(format!("{header}\n{body}"));
      }
      Err(err) => parts.push(format!("{header}\n[执行失败: {err}]")),
    }
  }
  let joined = parts.join("\n\n");
  let transcript = if discussion.is_empty() {
    "（你是本轮第一个发言的，还没有其他人的讨论发言）".to_string()
  } else {
    truncate_discussion_transcript(discussion, 6000)
  };
  let self_tag = self_label.trim().trim_start_matches('@');
  if is_hark {
    return format!(
      "@{self_tag}，现在轮到你发言了，请直接回复。\n\n原始需求：\n{goal_clip}\n\n各位同事已经各自完成了一部分，初步结果如下：\n{joined}\n\n刚才的讨论记录：\n{transcript}\n\n现在请你谈谈看法（第 {discussion_round}/{total_discussion_rounds} 轮讨论）：指出其他人结果里的问题或遗漏、补充你认为缺失的内容、或者对有分歧的地方说明你支持哪种做法及理由。直接说你的观点即可，不要重复你已经提交过的内容，也不要重新分配任务。"
    );
  }
  format!(
    "@{self_tag}，现在轮到你发言了（自由讨论第 {discussion_round}/{total_discussion_rounds} 轮），请直接回复。\n\n你正在参加一个多成员协作群聊的自由讨论阶段，你的名字是「{self_label}」。\n\n用户目标：\n{goal_clip}\n\n各成员的初步结果：\n{joined}\n\n此前的讨论发言：\n{transcript}\n\n请你自由发言：可以反驳或质疑其他成员的观点、补充遗漏、指出风险，也可以用 @成员名 追问某位成员。直接说观点和理由，不要重复你已提交的初步结果，不要重新拆解派活；没有新观点时简短说明你认同谁的方案即可。"
  )
}

fn strip_trailing_parens(raw: &str) -> &str {
  let trimmed = raw.trim();
  for (open, close) in [('（', '）'), ('(', ')')] {
    if trimmed.ends_with(close) {
      if let Some(pos) = trimmed.rfind(open) {
        let prefix = trimmed[..pos].trim();
        if !prefix.is_empty() {
          return prefix;
        }
      }
    }
  }
  trimmed
}

fn normalize_parens(raw: &str) -> String {
  raw.replace('（', "(").replace('）', ")")
}

fn match_worker<'a>(
  raw_name: &str,
  workers: &'a [CommanderWorker],
  commander_key: &AccountKey,
  allow_bare_slot: bool,
) -> Option<&'a CommanderWorker> {
  let trimmed = raw_name
    .trim()
    .trim_matches(['*', '_', '`'])
    .trim();
  if trimmed.is_empty() {
    return None;
  }

  let has_at = trimmed.starts_with('@');
  let clean = trimmed.trim_start_matches('@').trim();
  if clean.is_empty() {
    return None;
  }

  let norm_clean = normalize_parens(clean);
  if let Some(found) = workers.iter().find(|w| {
    if w.key == *commander_key {
      return false;
    }
    let tag = w.display_tag.trim().trim_start_matches('@');
    !tag.is_empty()
      && (tag.eq_ignore_ascii_case(clean)
        || normalize_parens(tag).eq_ignore_ascii_case(&norm_clean))
  }) {
    return Some(found);
  }

  let base_candidate = strip_trailing_parens(clean);
  let slot_candidate = if let Some(rest) = base_candidate.strip_prefix("协作者") {
    Some(rest.trim())
  } else if has_at || allow_bare_slot {
    Some(base_candidate)
  } else {
    None
  };

  // 1. Unique slot match (e.g. @A, 协作者A, @协作者A, or bare A when allow_bare_slot=true)
  if let Some(slot_cand) = slot_candidate {
    if !slot_cand.is_empty() {
      if let Some(found) = workers
        .iter()
        .find(|w| w.key != *commander_key && w.slot.eq_ignore_ascii_case(slot_cand))
      {
        return Some(found);
      }
    }
  }

  // 2. Exact alias match; "@名字（平台）" 时用括号里的平台消歧同名成员
  let paren_hint = {
    let t = clean.trim();
    let hint = [('（', '）'), ('(', ')')].iter().find_map(|(open, close)| {
      if t.ends_with(*close) {
        t.rfind(*open).map(|pos| t[pos + open.len_utf8()..t.len() - close.len_utf8()].trim())
      } else {
        None
      }
    });
    hint.filter(|h| !h.is_empty())
  };
  let alias_matches: Vec<&CommanderWorker> = workers
    .iter()
    .filter(|w| {
      w.key != *commander_key
        && (w.alias.trim().eq_ignore_ascii_case(clean)
          || w.alias.trim().eq_ignore_ascii_case(base_candidate))
    })
    .collect();
  if alias_matches.len() == 1 {
    return Some(alias_matches[0]);
  }
  if alias_matches.len() > 1 {
    if let Some(hint) = paren_hint {
      let hint_base = hint.split('#').next().unwrap_or(hint).trim();
      if let Some(found) = alias_matches.iter().find(|w| {
        w.provider_short.trim().eq_ignore_ascii_case(hint_base)
          || w
            .display_tag
            .trim()
            .trim_start_matches('@')
            .eq_ignore_ascii_case(clean)
          || normalize_parens(w.display_tag.trim().trim_start_matches('@'))
            .eq_ignore_ascii_case(&norm_clean)
      }) {
        return Some(found);
      }
    }
    // 同名无法消歧时不乱派，交给兜底广播
    return None;
  }

  // 2.5 登录邮箱匹配：账号改名前 alias 就是邮箱，指挥官可能按旧名
  // @邮箱全称或 @邮箱前缀派活。邮箱全称精确匹配；前缀仅唯一时匹配。
  let email_matches: Vec<&CommanderWorker> = workers
    .iter()
    .filter(|w| {
      w.key != *commander_key
        && w.email.as_deref().is_some_and(|email| {
          let email = email.trim();
          !email.is_empty()
            && (email.eq_ignore_ascii_case(clean)
              || email.eq_ignore_ascii_case(base_candidate))
        })
    })
    .collect();
  if email_matches.len() == 1 {
    return Some(email_matches[0]);
  }
  if email_matches.len() > 1 {
    return None;
  }
  if base_candidate.chars().count() >= 2 && !base_candidate.contains('@') {
    let local_matches: Vec<&CommanderWorker> = workers
      .iter()
      .filter(|w| {
        w.key != *commander_key
          && w.email.as_deref().is_some_and(|email| {
            email
              .trim()
              .split_once('@')
              .is_some_and(|(local, _)| local.eq_ignore_ascii_case(base_candidate))
          })
      })
      .collect();
    if local_matches.len() == 1 {
      return Some(local_matches[0]);
    }
    if local_matches.len() > 1 {
      return None;
    }
  }

  // 3. Unique prefix match (e.g. Cue role name before "·" or partial unique prefix)
  let lower = base_candidate.to_ascii_lowercase();
  if lower.chars().count() >= 2 {
    let prefix_matches: Vec<&CommanderWorker> = workers
      .iter()
      .filter(|w| {
        if w.key == *commander_key {
          return false;
        }
        let a_trim = w.alias.trim();
        let a_low = a_trim.to_ascii_lowercase();
        !a_low.is_empty() && a_low.starts_with(&lower)
      })
      .collect();
    if prefix_matches.len() == 1 {
      return Some(prefix_matches[0]);
    }
  }
  None
}

fn strip_list_prefix(line: &str) -> &str {
  let mut s = line.trim_start();
  loop {
    let before = s;
    for marker in ["- ", "* ", "• "] {
      if let Some(rest) = s.strip_prefix(marker) {
        s = rest.trim_start();
      }
    }
    let digit_len = s.bytes().take_while(|b| b.is_ascii_digit()).count();
    if digit_len > 0 && digit_len <= 2 {
      let after_digits = &s[digit_len..];
      if let Some(rest) = after_digits
        .strip_prefix('.')
        .or_else(|| after_digits.strip_prefix(')'))
        .or_else(|| after_digits.strip_prefix('、'))
      {
        if !rest.is_empty() {
          s = rest.trim_start();
        }
      }
    }
    if s == before {
      break;
    }
  }
  s
}


/// 大小写不敏感（仅 ASCII）的安全前缀匹配，避免按字节切中文字符串 panic。
fn starts_with_label(text: &str, label: &str) -> bool {
  text
    .get(..label.len())
    .is_some_and(|head| head.eq_ignore_ascii_case(label))
}

enum MentionTarget<'a> {
  All,
  Workers(Vec<&'a CommanderWorker>),
}

/// 某位成员可被 @ 命中的全部写法（长者优先匹配，避免前缀截断）。
fn worker_mention_labels(w: &CommanderWorker) -> Vec<String> {
  let mut labels = Vec::new();
  let tag = w.display_tag.trim().trim_start_matches('@');
  if !tag.is_empty() {
    labels.push(tag.to_string());
    labels.push(normalize_parens(tag));
    // 全角括号写法：@名字（平台）
    labels.push(tag.replace('(', "（").replace(')', "）"));
  }
  let alias = w.alias.trim();
  if !alias.is_empty() {
    labels.push(alias.to_string());
    let provider = w.provider_short.trim();
    if !provider.is_empty() {
      labels.push(format!("{alias}({provider})"));
      labels.push(format!("{alias}（{provider}）"));
    }
  }
  // 登录邮箱（改名前旧名）也作点名标识，@邮箱全称/前缀都能派上
  if let Some(email) = w.email.as_deref().map(str::trim).filter(|e| !e.is_empty()) {
    labels.push(email.to_string());
    if let Some((local, _)) = email.split_once('@') {
      if local.chars().count() >= 2 {
        labels.push(local.to_string());
      }
    }
  }
  if !w.slot.trim().is_empty() {
    labels.push(format!("协作者{}", w.slot.trim()));
    labels.push(w.slot.trim().to_string());
    let provider = w.provider_short.trim();
    if !provider.is_empty() {
      labels.push(format!("{}({provider})", w.slot.trim()));
      labels.push(format!("{}（{provider}）", w.slot.trim()));
    }
  }
  labels.sort_by(|a, b| b.chars().count().cmp(&a.chars().count()));
  labels.dedup();
  labels
}

/// 解析一段纯 @ 点名文本（可同时 @ 多人），如 "@小明 @小红"、"@「小明」、@小红（Muse）"、
/// "@全体成员"。整段必须全部由点名与分隔符构成，否则返回 None。
fn parse_mention_segment<'a>(
  segment: &str,
  workers: &'a [CommanderWorker],
  commander_key: &AccountKey,
) -> Option<MentionTarget<'a>> {
  let mut rest = segment.trim().trim_matches(['*', '_', '`']).trim();
  let mut found: Vec<&CommanderWorker> = Vec::new();
  let mut all = false;
  while !rest.is_empty() {
    // 跳过分隔符
    let trimmed = rest
      .trim_start_matches([' ', '\t', '、', '，', ',', '；', ';', '·', '/', '*', '_', '`'])
      .trim_start();
    rest = if let Some(after_he) = trimmed.strip_prefix('和') {
      // "和" 只在后面紧跟 @ 时才当分隔符，避免吃掉名字里的字
      if after_he.trim_start().starts_with('@') {
        after_he.trim_start()
      } else {
        trimmed
      }
    } else {
      trimmed
    };
    if rest.is_empty() {
      break;
    }
    // 点名后的括号后缀（如 @小明（Muse）里未被标识匹配吃掉的部分）直接消费
    if !found.is_empty() && (rest.starts_with('（') || rest.starts_with('(')) {
      let close = if rest.starts_with('（') { '）' } else { ')' };
      if let Some(end) = rest.find(close) {
        rest = &rest[end + close.len_utf8()..];
        continue;
      }
    }
    let Some(after_at) = rest.strip_prefix('@') else {
      // 无 @ 的 "协作者A" 写法
      if rest.starts_with("协作者") {
        if let Some(w) = match_worker(rest, workers, commander_key, false) {
          if !found.iter().any(|f| f.key == w.key) {
            found.push(w);
          }
          // 消费掉 "协作者X" token
          let token_len = rest
            .find(|c: char| c.is_whitespace() || "、，,；;".contains(c))
            .unwrap_or(rest.len());
          rest = &rest[token_len..];
          continue;
        }
      }
      return None;
    };
    let after_at = after_at.trim_start();
    // @全体成员 / @全体 / @所有人 / @all
    let mut consumed_all = false;
    for kw in ["全体成员", "全体", "所有人"] {
      if let Some(after) = after_at.strip_prefix(kw) {
        all = true;
        consumed_all = true;
        rest = after;
        break;
      }
    }
    if consumed_all {
      continue;
    }
    if starts_with_label(after_at, "all") {
      let after = &after_at[3..];
      if after.chars().next().is_none_or(|c| !c.is_ascii_alphanumeric()) {
        all = true;
        rest = after;
        continue;
      }
    }
    // @「名字」/ @『名字』
    if let Some(inner) = after_at
      .strip_prefix('「')
      .and_then(|s| s.split_once('」'))
      .or_else(|| after_at.strip_prefix('『').and_then(|s| s.split_once('』')))
    {
      let (name, after) = inner;
      let w = match_worker(name.trim(), workers, commander_key, false)?;
      if !found.iter().any(|f| f.key == w.key) {
        found.push(w);
      }
      rest = after;
      continue;
    }
    // 已知成员标识最长匹配（显示标签/别名/别名(平台)/槽位）
    let mut best: Option<(&CommanderWorker, usize)> = None;
    for w in workers.iter().filter(|w| w.key != *commander_key) {
      for label in worker_mention_labels(w) {
        if label.is_empty() || label.len() > after_at.len() {
          continue;
        }
        if starts_with_label(after_at, &label) {
          let better = best.is_none_or(|(_, len)| label.len() > len);
          if better {
            best = Some((w, label.len()));
          }
        }
      }
    }
    if let Some((w, len)) = best {
      if !found.iter().any(|f| f.key == w.key) {
        found.push(w);
      }
      rest = &after_at[len..];
      continue;
    }
    // 兜底：取到下一个分隔符为止的 token 再匹配
    let token_end = after_at
      .find(|c: char| c.is_whitespace() || "、，,；;".contains(c))
      .unwrap_or(after_at.len());
    let token = &after_at[..token_end];
    let w = match_worker(token, workers, commander_key, false)?;
    if !found.iter().any(|f| f.key == w.key) {
      found.push(w);
    }
    rest = &after_at[token_end..];
  }
  if all {
    return Some(MentionTarget::All);
  }
  if found.is_empty() {
    None
  } else {
    Some(MentionTarget::Workers(found))
  }
}

fn expand_mention_target<'a>(
  target: MentionTarget<'a>,
  workers: &'a [CommanderWorker],
  commander_key: &AccountKey,
) -> Vec<&'a CommanderWorker> {
  match target {
    MentionTarget::All => workers
      .iter()
      .filter(|w| w.key != *commander_key)
      .collect(),
    MentionTarget::Workers(list) => list,
  }
}

fn parse_directive_line<'a>(
  raw_line: &str,
  workers: &'a [CommanderWorker],
  commander_key: &AccountKey,
) -> Option<(Vec<&'a CommanderWorker>, String)> {
  let after_list = strip_list_prefix(raw_line);
  let s = after_list.trim_start_matches(['*', '_', '`']).trim_start();
  if !(s.starts_with('@') || s.starts_with("协作者")) {
    return None;
  }

  // 格式一：@成员名 [ @成员名2 ...] [:：] 任务内容（冒号可有可无，
  // 一条任务同时 @ 多人时拆给每个被 @ 的成员）
  let colon = match (s.find(':'), s.find('：')) {
    (Some(a), Some(b)) => Some(if a < b { (a, 1) } else { (b, '：'.len_utf8()) }),
    (Some(a), None) => Some((a, 1)),
    (None, Some(b)) => Some((b, '：'.len_utf8())),
    (None, None) => None,
  };
  if let Some((colon_pos, colon_len)) = colon {
    let before = s[..colon_pos].trim().trim_end_matches(['*', '_', '`']).trim();
    if !before.is_empty()
      && before.chars().count() <= 160
      && !before.contains(['。', '！', '？'])
    {
      if let Some(target) = parse_mention_segment(before, workers, commander_key) {
        let after = s[colon_pos + colon_len..]
          .trim_start_matches(['*', '_', '`'])
          .trim();
        let list = expand_mention_target(target, workers, commander_key);
        if !list.is_empty() {
          return Some((list, after.to_string()));
        }
      }
    }
  }

  // 格式二：无冒号 "@成员名 任务内容" / "@成员名 @成员名2 共同任务"
  // 逐个消费行首的 @ 点名，剩余文本即任务。
  let mut rest = s;
  let mut mentioned: Vec<&CommanderWorker> = Vec::new();
  let mut all = false;
  loop {
    let cur = rest
      .trim_start_matches([' ', '\t', '、', '，', ',', '；', ';', '*', '_', '`'])
      .trim_start();
    if !cur.starts_with('@') && !cur.starts_with("协作者") {
      rest = cur;
      break;
    }
    // 试探消费一个点名：找到下一个 @ 或空白边界做候选段
    let mut consumed = false;
    // 先试 @「名字」整体
    if let Some(after_at) = cur.strip_prefix('@') {
      let after_at = after_at.trim_start();
      for kw in ["全体成员", "全体", "所有人"] {
        if let Some(after) = after_at.strip_prefix(kw) {
          all = true;
          rest = after;
          consumed = true;
          break;
        }
      }
      if consumed {
        continue;
      }
      if let Some((name, after)) = after_at
        .strip_prefix('「')
        .and_then(|x| x.split_once('」'))
        .or_else(|| after_at.strip_prefix('『').and_then(|x| x.split_once('』')))
      {
        if let Some(w) = match_worker(name.trim(), workers, commander_key, false) {
          if !mentioned.iter().any(|f| f.key == w.key) {
            mentioned.push(w);
          }
          rest = after;
          continue;
        }
        break;
      }
      // 已知标识最长匹配
      let mut best: Option<(&CommanderWorker, usize)> = None;
      for w in workers.iter().filter(|w| w.key != *commander_key) {
        for label in worker_mention_labels(w) {
          if !label.is_empty()
            && starts_with_label(after_at, &label)
            && best.is_none_or(|(_, len)| label.len() > len)
          {
            best = Some((w, label.len()));
          }
        }
      }
      if let Some((w, len)) = best {
        if !mentioned.iter().any(|f| f.key == w.key) {
          mentioned.push(w);
        }
        rest = &after_at[len..];
        continue;
      }
      break;
    }
    // "协作者A 任务"
    let token_end = cur
      .find(|c: char| c.is_whitespace() || "、，,；;".contains(c))
      .unwrap_or(cur.len());
    if let Some(w) = match_worker(&cur[..token_end], workers, commander_key, false) {
      if !mentioned.iter().any(|f| f.key == w.key) {
        mentioned.push(w);
      }
      rest = &cur[token_end..];
      continue;
    }
    break;
  }
  let body = rest
    .trim()
    .trim_start_matches([':', '：', '-', '—', '*', '_', '`'])
    .trim();
  if body.chars().count() < 2 {
    return None;
  }
  let list = if all {
    expand_mention_target(MentionTarget::All, workers, commander_key)
  } else {
    mentioned
  };
  if list.is_empty() {
    None
  } else {
    Some((list, body.to_string()))
  }
}

fn extract_dispatch_fenced_block(reply: &str) -> Option<(&str, &str)> {
  let mut fenced: Vec<(usize, String, &str)> = Vec::new();
  let mut offset = 0usize;
  while let Some(rel_start) = reply[offset..].find("```") {
    let start = offset + rel_start;
    let after_open = &reply[start + 3..];
    let Some(nl) = after_open.find('\n') else {
      break;
    };
    let lang = after_open[..nl].trim().to_ascii_lowercase();
    let body_offset = start + 3 + nl + 1;
    let Some(rel_end) = reply[body_offset..].find("```") else {
      break;
    };
    let block = reply[body_offset..body_offset + rel_end].trim();
    fenced.push((start, lang, block));
    offset = body_offset + rel_end + 3;
  }

  for target_lang in ["dispatch", "json", ""] {
    for (pos, lang, block) in fenced.iter().rev() {
      if lang == target_lang && serde_json::from_str::<DispatchEnvelope>(block).is_ok() {
        return Some((reply[..*pos].trim(), *block));
      }
    }
  }
  None
}

pub fn dot_dispatch_instruction(instruction: &str) -> String {
  format!(
    "{instruction}\n\n请在末尾附上完整的 ```dispatch 代码块，正文为 JSON。JSON 必须包含 tasks 数组，数组元素包含 member 和 task。member 保留上述完整成员标识，task 写出具体任务。直接答复时，把完整答复放在代码块前，tasks 留空。"
  )
}

pub fn has_complete_dispatch(reply: &str) -> bool {
  extract_dispatch_fenced_block(reply).is_some()
}

pub fn parse_commander_plan(
  reply: &str,
  workers: &[CommanderWorker],
  commander_key: &AccountKey,
) -> CommanderPlan {
  let trimmed = reply.trim();
  if trimmed.is_empty() {
    return CommanderPlan::FinalAnswer(String::new());
  }

  let mut tasks: Vec<CommanderDispatch> = Vec::new();
  let mut seen_keys: Vec<AccountKey> = Vec::new();

  // Strategy 1: Structured JSON ```dispatch``` / ```json``` block
  if let Some((lead_text, json_block)) = extract_dispatch_fenced_block(trimmed) {
    if let Ok(env) = serde_json::from_str::<DispatchEnvelope>(json_block) {
      for item in env.tasks {
        let inst = item.task.trim().to_string();
        if inst.is_empty() {
          continue;
        }
        // member 可同时 @ 多人（"@小明 @小红"）或 "@全体成员"，逐个拆发
        let targets: Vec<&CommanderWorker> =
          if item.member.contains('@') || item.member.contains("全体") {
            parse_mention_segment(item.member.trim(), workers, commander_key)
              .map(|t| expand_mention_target(t, workers, commander_key))
              .unwrap_or_default()
          } else {
            match_worker(&item.member, workers, commander_key, true)
              .into_iter()
              .collect()
          };
        for w in targets {
          if !seen_keys.contains(&w.key) {
            seen_keys.push(w.key.clone());
            tasks.push(CommanderDispatch {
              target_member: w.key.clone(),
              target_slot: w.slot.clone(),
              target_alias: w.alias.clone(),
              target_display_tag: w.display_tag.clone(),
              instruction: inst.clone(),
            });
            if tasks.len() >= MAX_DISPATCHES_PER_ROUND {
              break;
            }
          }
        }
        if tasks.len() >= MAX_DISPATCHES_PER_ROUND {
          break;
        }
      }
      if !tasks.is_empty() {
        let summary = env
          .summary
          .as_deref()
          .map(str::trim)
          .filter(|s| !s.is_empty())
          .unwrap_or(lead_text)
          .to_string();
        return CommanderPlan::Dispatch { summary, tasks };
      }
      if commander_key.provider_id.is_dot() {
        return CommanderPlan::FinalAnswer(env.summary.unwrap_or_else(|| lead_text.to_string()));
      }
    }
  }

  // Strategy 2: Inline slot / collaborator / alias directives (including markdown & multi-line continuation)
  let mut summary_lines: Vec<String> = Vec::new();
  // 当前打开的派活行对应的任务下标（一条任务 @ 多人时续行要补给每个人）
  let mut active_task_idxs: Vec<usize> = Vec::new();
  let mut in_code_fence = false;

  for line in trimmed.lines() {
    let l = line.trim();
    if l.starts_with("```") {
      in_code_fence = !in_code_fence;
      active_task_idxs.clear();
      summary_lines.push(l.to_string());
      continue;
    }
    if in_code_fence {
      summary_lines.push(line.to_string());
      continue;
    }
    if l.is_empty() {
      active_task_idxs.clear();
      continue;
    }

    if let Some((list, body)) = parse_directive_line(l, workers, commander_key) {
      active_task_idxs.clear();
      for w in list {
        if !seen_keys.contains(&w.key) && tasks.len() < MAX_DISPATCHES_PER_ROUND {
          seen_keys.push(w.key.clone());
          tasks.push(CommanderDispatch {
            target_member: w.key.clone(),
            target_slot: w.slot.clone(),
            target_alias: w.alias.clone(),
            target_display_tag: w.display_tag.clone(),
            instruction: body.clone(),
          });
          active_task_idxs.push(tasks.len() - 1);
        }
      }
      continue;
    }

    if !active_task_idxs.is_empty() {
      for idx in &active_task_idxs {
        if let Some(task) = tasks.get_mut(*idx) {
          if task.instruction.is_empty() {
            task.instruction.push_str(l);
          } else {
            task.instruction.push('\n');
            task.instruction.push_str(l);
          }
        }
      }
      continue;
    }

    summary_lines.push(l.to_string());
  }

  tasks.retain(|t| !t.instruction.trim().is_empty());

  if !tasks.is_empty() {
    return CommanderPlan::Dispatch {
      summary: summary_lines.join("\n"),
      tasks,
    };
  }

  CommanderPlan::FinalAnswer(trimmed.to_string())
}

fn is_word_boundary_char(ch: char) -> bool {
  ch.is_ascii_alphanumeric() || ch == '_'
}

pub fn replace_slot_mentions_for_display(reply: &str, workers: &[CommanderWorker]) -> String {
  if reply.is_empty() || workers.is_empty() {
    return reply.to_string();
  }
  let mut ordered: Vec<(&str, String)> = workers
    .iter()
    .filter_map(|w| {
      let slot = w.slot.trim();
      if slot.is_empty() {
        return None;
      }
      let tag = w.display_tag.trim().trim_start_matches('@');
      let label = if !tag.is_empty() {
        tag.to_string()
      } else {
        w.alias.trim().to_string()
      };
      if label.is_empty() {
        return None;
      }
      Some((slot, format!("@{label}")))
    })
    .collect();
  ordered.sort_by(|a, b| b.0.len().cmp(&a.0.len()));

  let mut out = String::with_capacity(reply.len() + 32);
  let mut idx = 0;
  let bytes = reply.as_bytes();
  while idx < bytes.len() {
    let rest = &reply[idx..];
    let mut matched = false;
    if rest.starts_with('@') {
      let prev_ok = reply[..idx]
        .chars()
        .next_back()
        .map(|c| !is_word_boundary_char(c))
        .unwrap_or(true);
      if prev_ok {
        let after_at = &rest[1..];
        for prefix in ["协作者", ""] {
          if let Some(after_prefix) = after_at.strip_prefix(prefix) {
            for (slot, rep) in &ordered {
              if after_prefix.starts_with(slot) {
                let after_slot = &after_prefix[slot.len()..];
                let next_ok = after_slot
                  .chars()
                  .next()
                  .map(|c| !is_word_boundary_char(c))
                  .unwrap_or(true);
                if next_ok {
                  out.push_str(rep);
                  idx += 1 + prefix.len() + slot.len();
                  matched = true;
                  break;
                }
              }
            }
          }
          if matched {
            break;
          }
        }
      }
    } else if let Some(after_prefix) = rest.strip_prefix("协作者") {
      for (slot, rep) in &ordered {
        if after_prefix.starts_with(slot) {
          let after_slot = &after_prefix[slot.len()..];
          let next_ok = after_slot
            .chars()
            .next()
            .map(|c| !is_word_boundary_char(c))
            .unwrap_or(true);
          if next_ok {
            out.push_str(rep);
            idx += "协作者".len() + slot.len();
            matched = true;
            break;
          }
        }
      }
    }

    if !matched {
      if let Some(ch) = rest.chars().next() {
        out.push(ch);
        idx += ch.len_utf8();
      } else {
        break;
      }
    }
  }
  out
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::providers::ProviderId;

  fn mk(pid: ProviderId, id: &str) -> AccountKey {
    AccountKey {
      provider_id: pid,
      uuid: format!("00000000-0000-4000-8000-00000000000{id}"),
    }
  }

  fn cw(key: AccountKey, slot: &str, alias: &str, provider_short: &str, role: Option<&str>) -> CommanderWorker {
    CommanderWorker {
      key,
      slot: slot.to_string(),
      alias: alias.to_string(),
      provider_short: provider_short.to_string(),
      display_tag: alias.to_string(),
      role: role.map(ToString::to_string),
      email: None,
    }
  }

  fn cwd(
    key: AccountKey,
    slot: &str,
    alias: &str,
    provider_short: &str,
    display_tag: &str,
    role: Option<&str>,
  ) -> CommanderWorker {
    CommanderWorker {
      key,
      slot: slot.to_string(),
      alias: alias.to_string(),
      provider_short: provider_short.to_string(),
      display_tag: display_tag.to_string(),
      role: role.map(ToString::to_string),
      email: None,
    }
  }

  #[test]
  fn parse_json_dispatch_block_extracts_tasks_dedups_and_excludes_commander() {
    let cmd = mk(ProviderId::muse(), "1");
    let w1 = mk(ProviderId::hark(), "2");
    let w2 = mk(ProviderId::cue(), "3#role_code");
    let workers = vec![
      cw(w1.clone(), "A", "Hark调研", "Hark", None),
      cw(w2.clone(), "B", "代码助手·Cue1", "Cue", None),
    ];

    let reply = r#"我将把任务拆分为两块并行推进。
```dispatch
{
  "tasks": [
    {"member": "@Muse主帅", "task": "不该派给自己"},
    {"member": "Hark调研", "task": "调研竞品价格"},
    {"member": "@代码助手·Cue1", "task": "编写解析脚本"},
    {"member": "Hark调研", "task": "重复派单应被忽略"}
  ]
}
```"#;

    let CommanderPlan::Dispatch { summary, tasks } = parse_commander_plan(reply, &workers, &cmd) else {
      panic!("expected dispatch");
    };
    assert_eq!(summary, "我将把任务拆分为两块并行推进。");
    assert_eq!(tasks.len(), 2);
    assert_eq!(tasks[0].target_member, w1);
    assert_eq!(tasks[0].target_slot, "A");
    assert_eq!(tasks[0].instruction, "调研竞品价格");
    assert_eq!(tasks[1].target_member, w2);
    assert_eq!(tasks[1].target_slot, "B");
    assert_eq!(tasks[1].instruction, "编写解析脚本");
  }

  #[test]
  fn parse_inline_at_lines_fallback_works() {
    let cmd = mk(ProviderId::muse(), "1");
    let w1 = mk(ProviderId::hark(), "2");
    let w2 = mk(ProviderId::dot(), "3");
    let workers = vec![
      cw(w1.clone(), "A", "检索员", "Hark", None),
      cw(w2.clone(), "B", "翻译官", "Dot", None),
    ];

    let reply = "分工如下：\n- @检索员：整理 2026 Q4 关键数据\n@翻译官: 把摘要译成地道英文";
    let CommanderPlan::Dispatch { summary, tasks } = parse_commander_plan(reply, &workers, &cmd) else {
      panic!("expected inline dispatch");
    };
    assert_eq!(summary, "分工如下：");
    assert_eq!(tasks.len(), 2);
    assert_eq!(tasks[0].target_member, w1);
    assert_eq!(tasks[0].instruction, "整理 2026 Q4 关键数据");
    assert_eq!(tasks[1].target_member, w2);
    assert_eq!(tasks[1].instruction, "把摘要译成地道英文");
  }

  #[test]
  fn parse_slot_directives_disambiguates_same_alias_workers_and_multiline_bullets() {
    let cmd = mk(ProviderId::cue(), "1");
    let w_muse = mk(ProviderId::muse(), "2");
    let w_hark = mk(ProviderId::hark(), "3");
    let workers = vec![
      cw(w_muse.clone(), "A", "brave.heart.jie@gmail.com", "Muse", Some("框架搭建")),
      cw(w_hark.clone(), "B", "brave.heart.jie@gmail.com", "Hark", Some("资料检索")),
    ];

    let reply = r#"拆解思路：先把框架搭出来，同时补充资料。

1. **@A（Muse）**：
- 搭建 Rust CLI 骨架
- 设计目录结构
- **协作者B**：搜集主流 Rust 学习路径与踩坑点

请按分工推进。"#;

    let CommanderPlan::Dispatch { summary, tasks } = parse_commander_plan(reply, &workers, &cmd) else {
      panic!("expected slot dispatch");
    };
    assert_eq!(tasks.len(), 2);
    assert_eq!(tasks[0].target_member, w_muse);
    assert_eq!(tasks[0].target_slot, "A");
    assert_eq!(tasks[0].instruction, "- 搭建 Rust CLI 骨架\n- 设计目录结构");
    assert_eq!(tasks[1].target_member, w_hark);
    assert_eq!(tasks[1].target_slot, "B");
    assert_eq!(tasks[1].instruction, "搜集主流 Rust 学习路径与踩坑点");
    assert_eq!(summary, "拆解思路：先把框架搭出来，同时补充资料。\n请按分工推进。");
  }

  #[test]
  fn hark_commander_prompt_avoids_wrapper_jargon_and_emails() {
    let w1 = mk(ProviderId::muse(), "2");
    let w2 = mk(ProviderId::cue(), "3");
    let workers = vec![
      cw(w1, "A", "brave.heart.jie@gmail.com", "Muse", Some("结构设计")),
      cw(w2, "B", "ldjx.tc@gmail.com", "Cue", None),
    ];

    let prompt = build_commander_system_instruction(1, 2, "帮我做一份Rust学习计划", &workers, true);
    assert!(!prompt.contains("群聊"));
    assert!(!prompt.contains("指挥官"));
    assert!(!prompt.contains("派单"));
    assert!(!prompt.contains("调度"));
    assert!(!prompt.contains("dispatch"));
    assert!(!prompt.contains("@gmail.com"));
    assert!(!prompt.contains("Muse"));
    assert!(!prompt.contains("Cue"));
    assert!(prompt.contains("协作者A（擅长：结构设计）"));
    assert!(prompt.contains("协作者B"));
    assert!(prompt.contains("@A:"));
    assert!(prompt.contains("帮我做一份Rust学习计划"));
  }

  #[test]
  fn plain_reply_with_bare_letter_colon_returns_final_answer() {
    let cmd = mk(ProviderId::muse(), "1");
    let w1 = mk(ProviderId::hark(), "2");
    let workers = vec![cw(w1, "A", "执行者", "Hark", None)];
    let reply = "综合各方意见：\nA: 方案一更稳妥\n建议选方案一。";
    assert_eq!(
      parse_commander_plan(reply, &workers, &cmd),
      CommanderPlan::FinalAnswer(reply.to_string())
    );
  }

  #[test]
  fn non_hark_commander_prompt_uses_display_tags_instead_of_slot_letters() {
    let w1 = mk(ProviderId::muse(), "2");
    let w2 = mk(ProviderId::hark(), "3");
    let workers = vec![
      cwd(
        w1,
        "A",
        "brave.heart.jie@gmail.com",
        "Muse",
        "brave.heart.jie@gmail.com(Muse)",
        Some("架构设计"),
      ),
      cwd(w2, "B", "小张", "Hark", "小张", None),
    ];

    let prompt = build_commander_system_instruction(1, 2, "设计后端", &workers, false);
    assert!(prompt.contains("@brave.heart.jie@gmail.com(Muse)"));
    assert!(prompt.contains("@小张"));
    assert!(!prompt.contains("@A:"));
    assert!(!prompt.contains("@B:"));
  }

  #[test]
  fn parse_commander_plan_matches_disambiguated_display_tags_and_fullwidth_parens() {
    let cmd = mk(ProviderId::cue(), "1");
    let w1 = mk(ProviderId::muse(), "aa1122");
    let w2 = mk(ProviderId::muse(), "bb3344");
    let w3 = mk(ProviderId::hark(), "cc5566");
    let workers = vec![
      cwd(
        w1.clone(),
        "A",
        "brave.heart.jie@gmail.com",
        "Muse",
        "brave.heart.jie@gmail.com(Muse#000000)",
        None,
      ),
      cwd(
        w2.clone(),
        "B",
        "brave.heart.jie@gmail.com",
        "Muse",
        "brave.heart.jie@gmail.com(Muse#000000-2)",
        None,
      ),
      cwd(w3.clone(), "C", "我的研究号", "Hark", "我的研究号(Hark)", None),
    ];

    let reply = "拆解如下：\n@brave.heart.jie@gmail.com(Muse#000000): 写主模块\n- **@我的研究号（Hark）**：查资料";
    let CommanderPlan::Dispatch { tasks, .. } = parse_commander_plan(reply, &workers, &cmd) else {
      panic!("expected dispatch");
    };
    assert_eq!(tasks.len(), 2);
    assert_eq!(tasks[0].target_member, w1);
    assert_eq!(tasks[0].target_display_tag, "brave.heart.jie@gmail.com(Muse#000000)");
    assert_eq!(tasks[0].instruction, "写主模块");
    assert_eq!(tasks[1].target_member, w3);
    assert_eq!(tasks[1].target_display_tag, "我的研究号(Hark)");
    assert_eq!(tasks[1].instruction, "查资料");
  }

  #[test]
  fn replace_slot_mentions_rewrites_hark_slots_safely() {
    let w1 = mk(ProviderId::muse(), "2");
    let w2 = mk(ProviderId::cue(), "3");
    let workers = vec![
      cwd(w1, "A", "brave.heart.jie@gmail.com", "Muse", "brave.heart.jie@gmail.com(Muse)", None),
      cwd(w2, "B", "小李", "Cue", "小李", None),
    ];

    let raw = "安排如下：\n@A: 负责框架\n@协作者B：负责文档\n请协作者A注意保留 @API 和 user@A.com 原样。";
    let out = replace_slot_mentions_for_display(raw, &workers);
    assert_eq!(
      out,
      "安排如下：\n@brave.heart.jie@gmail.com(Muse): 负责框架\n@小李：负责文档\n请@brave.heart.jie@gmail.com(Muse)注意保留 @API 和 user@A.com 原样。"
    );
  }
  #[test]
  fn discussion_transcript_truncates_to_recent_entries() {
    let entries: Vec<(String, String)> = (0..10)
      .map(|i| (format!("成员{i}"), "观".repeat(500)))
      .collect();
    let out = truncate_discussion_transcript(&entries, 1200);
    assert!(out.contains("已截断"));
    assert!(out.contains("成员9"));
    assert!(!out.contains("成员0"));
    let short = truncate_discussion_transcript(&entries[..2], 6000);
    assert!(!short.contains("已截断"));
    assert!(short.contains("【成员0】"));
  }

  #[test]
  fn discussion_instruction_includes_results_and_prior_speech() {
    let results = vec![
      ("A".to_string(), "小明".to_string(), Ok("方案一".to_string())),
      ("B".to_string(), "小红".to_string(), Err("超时".to_string())),
    ];
    let discussion = vec![("小明".to_string(), "我觉得方案一更稳".to_string())];
    let prompt = build_discussion_instruction("做个计划", "小红", &results, &discussion, 1, 2, false);
    assert!(prompt.contains("自由讨论"));
    assert!(prompt.contains("方案一"));
    assert!(prompt.contains("【小明】我觉得方案一更稳"));
    assert!(prompt.contains("执行失败"));
  }

  #[test]
  fn parse_multi_at_line_dispatches_to_every_mentioned_member() {
    let cmd = mk(ProviderId::muse(), "1");
    let w1 = mk(ProviderId::muse(), "2");
    let w2 = mk(ProviderId::hark(), "3");
    let w3 = mk(ProviderId::cue(), "4");
    let workers = vec![
      cw(w1.clone(), "A", "小明", "Muse", None),
      cw(w2.clone(), "B", "小红", "Hark", None),
      cw(w3.clone(), "C", "小刚", "Cue", None),
    ];
    // 一条任务同时 @ 多人
    let reply = "分工如下：\n@小明 @小红: 共同调研竞品并给出结论\n@小刚：写汇总脚本";
    let CommanderPlan::Dispatch { tasks, .. } = parse_commander_plan(reply, &workers, &cmd) else {
      panic!("expected dispatch");
    };
    assert_eq!(tasks.len(), 3);
    assert_eq!(tasks[0].target_member, w1);
    assert_eq!(tasks[1].target_member, w2);
    assert_eq!(tasks[0].instruction, "共同调研竞品并给出结论");
    assert_eq!(tasks[1].instruction, "共同调研竞品并给出结论");
    assert_eq!(tasks[2].target_member, w3);
  }

  #[test]
  fn parse_bracket_and_provider_paren_and_no_colon_mentions() {
    let cmd = mk(ProviderId::cue(), "1");
    let w1 = mk(ProviderId::muse(), "2");
    let w2 = mk(ProviderId::hark(), "3");
    let w3 = mk(ProviderId::muse(), "4");
    // w1/w3 同名，靠（平台）消歧；w2 用 @「名字」
    let workers = vec![
      cwd(w1.clone(), "A", "研究号", "Muse", "研究号(Muse)", None),
      cw(w2.clone(), "B", "小红", "Hark", None),
      cwd(w3.clone(), "C", "研究号", "Cue", "研究号(Cue)", None),
    ];
    let reply = "@「小红」: 整理数据\n@研究号（Muse）负责写分析报告\n@研究号(Cue)：做图表";
    let CommanderPlan::Dispatch { tasks, .. } = parse_commander_plan(reply, &workers, &cmd) else {
      panic!("expected dispatch");
    };
    assert_eq!(tasks.len(), 3);
    assert_eq!(tasks[0].target_member, w2);
    assert_eq!(tasks[0].instruction, "整理数据");
    assert_eq!(tasks[1].target_member, w1);
    assert_eq!(tasks[1].instruction, "负责写分析报告");
    assert_eq!(tasks[2].target_member, w3);
    assert_eq!(tasks[2].instruction, "做图表");
  }

  #[test]
  fn parse_at_all_and_json_multi_member() {
    let cmd = mk(ProviderId::muse(), "1");
    let w1 = mk(ProviderId::muse(), "2");
    let w2 = mk(ProviderId::hark(), "3");
    let workers = vec![
      cw(w1.clone(), "A", "小明", "Muse", None),
      cw(w2.clone(), "B", "小红", "Hark", None),
    ];
    let reply = "@全体成员: 各自给出一个方案";
    let CommanderPlan::Dispatch { tasks, .. } = parse_commander_plan(reply, &workers, &cmd) else {
      panic!("expected dispatch");
    };
    assert_eq!(tasks.len(), 2);

    let reply = "```dispatch\n{\"tasks\":[{\"member\":\"@小明 @小红\",\"task\":\"共同完成\"}]}\n```";
    let CommanderPlan::Dispatch { tasks, .. } = parse_commander_plan(reply, &workers, &cmd) else {
      panic!("expected json dispatch");
    };
    assert_eq!(tasks.len(), 2);
    assert_eq!(tasks[0].instruction, "共同完成");
    assert_eq!(tasks[1].instruction, "共同完成");
  }

  #[test]
  fn worker_and_discussion_instructions_start_with_at_mention() {
    let inst = build_worker_task_instruction("指挥官", "小明", "目标", "子任务", false);
    assert!(inst.starts_with("@小明，指挥官已派活给你，请直接执行并回复。"));
    let results = vec![("A".to_string(), "小明".to_string(), Ok("产出".to_string()))];
    let disc = build_discussion_instruction("目标", "小红", &results, &[], 1, 2, false);
    assert!(disc.starts_with("@小红，现在轮到你发言了"));
  }

  #[test]
  fn fallback_broadcast_covers_all_workers() {
    let w1 = mk(ProviderId::muse(), "2");
    let w2 = mk(ProviderId::hark(), "3");
    let workers = vec![
      cw(w1.clone(), "A", "小明", "Muse", None),
      cw(w2.clone(), "B", "小红", "Hark", None),
    ];
    let tasks = build_fallback_broadcast_tasks(&workers, "做一份计划");
    assert_eq!(tasks.len(), 2);
    assert!(tasks.iter().all(|t| t.instruction.contains("@全体成员")));
    assert!(tasks.iter().all(|t| t.instruction.contains("做一份计划")));
    // 指挥官提示词明确要求 @ 点名且可同时 @ 多人
    let prompt = build_commander_system_instruction(1, 2, "做一份计划", &workers, false);
    assert!(prompt.contains("@小明 @小红:"));
    assert!(prompt.contains("@全体成员:"));
    assert!(prompt.contains("没有被 @ 到的成员不会收到任务"));
  }

  #[test]
  fn synthesis_instruction_includes_discussion() {
    let results = vec![("A".to_string(), "小明".to_string(), Ok("产出".to_string()))];
    let discussion = vec![("小红".to_string(), "反对方案一".to_string())];
    let prompt = build_commander_synthesis_instruction(1, 1, "目标", &results, &discussion, false);
    assert!(prompt.contains("自由讨论记录"));
    assert!(prompt.contains("反对方案一"));
    let plain = build_commander_synthesis_instruction(1, 1, "目标", &results, &[], false);
    assert!(!plain.contains("自由讨论记录"));
  }

  #[test]
  fn member_failure_reasons_are_plain_and_nudge_rules() {
    use crate::storage::GroupReplyStatus as St;
    assert!(plain_member_failure_reason(&St::NeedsAuth, Some("401"), false).contains("重新登录"));
    assert!(!should_nudge_member(&St::NeedsAuth, Some("401"), false));
    assert!(plain_member_failure_reason(&St::WaitingApproval, None, false).contains("审批"));
    assert!(!should_nudge_member(&St::WaitingApproval, None, false));
    assert!(plain_member_failure_reason(
      &St::Error, Some("Muse chat.stream 返回 HTTP 502: startup_not_ready"), false
    ).contains("服务器未就绪"));
    assert!(should_nudge_member(&St::Error, Some("startup_not_ready"), false));
    assert!(plain_member_failure_reason(&St::Done, None, true).contains("回复为空"));
    assert!(should_nudge_member(&St::Done, None, true));
    assert!(!should_nudge_member(&St::Done, None, false));
    assert!(!should_nudge_member(&St::Error, Some("已手动停止接力"), false));
    assert!(plain_member_failure_reason(&St::Error, Some("请求超时"), false).contains("超时"));
  }

  #[test]
  fn commander_routing_only_commander_target_still_pipelines() {
    let cmd = mk(ProviderId::muse(), "1");
    let w1 = mk(ProviderId::muse(), "2");
    // 无显式目标 → 流水线
    assert_eq!(
      classify_commander_routing(true, false, &[], &[], false, Some(&cmd)),
      CommanderRouting::Pipeline
    );
    // 只 @指挥官 → 流水线（核心修复）
    assert_eq!(
      classify_commander_routing(true, false, std::slice::from_ref(&cmd), &[], false, Some(&cmd)),
      CommanderRouting::Pipeline
    );
    // chips 只选指挥官 → 流水线
    assert_eq!(
      classify_commander_routing(true, false, &[], std::slice::from_ref(&cmd), false, Some(&cmd)),
      CommanderRouting::Pipeline
    );
    // 正文 @指挥官 时残留 chips 选了别人也不抑制（正文优先，与派发解析一致）
    assert_eq!(
      classify_commander_routing(
        true, false, std::slice::from_ref(&cmd), std::slice::from_ref(&w1), false, Some(&cmd)
      ),
      CommanderRouting::Pipeline
    );
    // @其他成员 / @指挥官+其他成员 / @全体 / 自动渠道 → 手动直达
    assert_eq!(
      classify_commander_routing(true, false, std::slice::from_ref(&w1), &[], false, Some(&cmd)),
      CommanderRouting::ManualDirect
    );
    assert_eq!(
      classify_commander_routing(true, false, &[cmd.clone(), w1.clone()], &[], false, Some(&cmd)),
      CommanderRouting::ManualDirect
    );
    assert_eq!(
      classify_commander_routing(true, true, &[], &[], false, Some(&cmd)),
      CommanderRouting::ManualDirect
    );
    assert_eq!(
      classify_commander_routing(true, false, std::slice::from_ref(&cmd), &[], true, Some(&cmd)),
      CommanderRouting::ManualDirect
    );
    // 非指挥官模式不适用；指挥官未知时显式目标按手动直达
    assert_eq!(
      classify_commander_routing(false, false, &[], &[], false, Some(&cmd)),
      CommanderRouting::NotCommander
    );
    assert_eq!(
      classify_commander_routing(true, false, std::slice::from_ref(&w1), &[], false, None),
      CommanderRouting::ManualDirect
    );
  }

  #[test]
  fn unmatched_mentions_detected_and_email_old_name_matches() {
    let cmd = mk(ProviderId::muse(), "1");
    let w1 = mk(ProviderId::muse(), "2");
    let w2 = mk(ProviderId::hark(), "3");
    let mut worker1 = cw(w1.clone(), "A", "小明", "Muse", None);
    worker1.email = Some("xiaoming@example.com".to_string());
    let workers = vec![worker1, cw(w2.clone(), "B", "小红", "Hark", None)];

    // 改名前旧名（邮箱全称/前缀）能匹配，不报未匹配
    assert!(find_unmatched_commander_mentions(
      "@xiaoming@example.com: 写报告", &workers, &cmd
    ).is_empty());
    assert!(find_unmatched_commander_mentions(
      "@xiaoming: 写报告", &workers, &cmd
    ).is_empty());
    // 正常 @成员、@全体成员不报
    assert!(find_unmatched_commander_mentions(
      "@小明: 写报告\n@全体成员: 都看一下", &workers, &cmd
    ).is_empty());
    // @不存在的旧名/被排除成员要报，去重
    let unmatched = find_unmatched_commander_mentions(
      "@老王: 你来做\n@小明: 你复核\n@老王: 再确认\n@「不存在的人」: 帮忙",
      &workers, &cmd,
    );
    assert_eq!(unmatched, vec!["老王".to_string(), "不存在的人".to_string()]);
    // 邮箱正文不当提及
    assert!(find_unmatched_commander_mentions(
      "联系我 foo@bar.com 即可", &workers, &cmd
    ).is_empty());
    // 邮箱旧名派活能解析成任务
    let plan = parse_commander_plan("@xiaoming@example.com: 写一份报告", &workers, &cmd);
    match plan {
      CommanderPlan::Dispatch { tasks, .. } => {
        assert_eq!(tasks.len(), 1);
        assert_eq!(tasks[0].target_member, w1);
      }
      other => panic!("expected dispatch via email old name, got {other:?}"),
    }
  }

  #[test]
  fn stale_pending_bubble_threshold() {
    use crate::storage::GroupReplyStatus as St;
    let now = 1_000_000_000u64;
    assert!(is_stale_pending_bubble(&St::Queued, now - 11 * 60 * 1000, now));
    assert!(is_stale_pending_bubble(&St::Streaming, now - 11 * 60 * 1000, now));
    assert!(!is_stale_pending_bubble(&St::Sending, now - 9 * 60 * 1000, now));
    assert!(!is_stale_pending_bubble(&St::Done, now - 60 * 60 * 1000, now));
    assert!(!is_stale_pending_bubble(&St::Error, now - 60 * 60 * 1000, now));
    assert!(!is_stale_pending_bubble(&St::Queued, 0, now));
  }

  #[test]
  fn nudge_instruction_mentions_member_and_dedups() {
    let inst = build_nudge_instruction("小明", "@小明，指挥官已派活给你。子任务：写报告", true);
    assert!(inst.starts_with("@小明，你还没回复指挥官派给你的任务"));
    assert!(inst.contains("不要重复执行"));
    assert!(inst.contains("写报告"));
    let plain = build_nudge_instruction("小明", "子任务", false);
    assert!(!plain.contains("不要重复执行"));
  }
}
