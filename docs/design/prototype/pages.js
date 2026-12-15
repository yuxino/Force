function activityLabel(key) {
  return activityTag(key).name;
}

function activityOptionsHtml(selectedKey = '') {
  return settingsTags
    .map((tag) => `<option value="${escapeHtml(tag.id)}"${tag.id === selectedKey ? ' selected' : ''}>${escapeHtml(tag.name)}</option>`)
    .join('');
}

function taskDisplaySeconds(task) {
  if (task.mode === 'countdown' && task.targetMinutes) {
    return Math.max(0, task.targetMinutes * 60 - task.elapsed);
  }
  return task.elapsed;
}

function focusGoalSeconds() {
  const minutes = Number(state.dailyGoal);
  return (Number.isFinite(minutes) && minutes > 0 ? minutes : 120) * 60;
}

function focusSummaryHtml() {
  const focus = focusSecondsForDate(TODAY_KEY);
  const goal = focusGoalSeconds();
  const percent = Math.round(focus / goal * 100);
  const width = clamp(percent, 0, 100);
  return `
    <div class="today-summary">
      <div class="today-meta">
        <span class="today-date">12月14日 周一</span>
        <span>目标 ${formatShortDuration(goal)}</span>
      </div>
      <div class="today-focus-row">
        <span class="today-focus-value"><span class="today-focus-label">今日专注</span><span id="focusTodayValue">${formatShortDuration(focus)}</span></span>
        <span class="today-focus-goal" id="focusTodayPercent">${percent}%</span>
      </div>
      <div class="goal-line"><span id="focusTodayBar" style="width:${width}%"></span></div>
    </div>
  `;
}

function focusTimerSubText(task) {
  if (task.mode === 'countdown' && task.targetMinutes) {
    const used = formatCompactClock(Math.min(task.elapsed, task.targetMinutes * 60));
    const target = formatCompactClock(task.targetMinutes * 60);
    if (task.status === 'paused') return `已用 ${used} / ${target}`;
    const remaining = Math.max(0, task.targetMinutes * 60 - task.elapsed);
    return `预计 ${minutesToLabel(MOCK_NOW_MINUTES + remaining / 60)} 结束`;
  }
  return `本次开始于 ${minutesToLabel(task.sessionStart ?? MOCK_NOW_MINUTES)}`;
}

function focusActivePanelHtml(task) {
  const activity = activityTag(task.activityKey);
  const countdown = task.mode === 'countdown' && task.targetMinutes;
  const seconds = taskDisplaySeconds(task);
  const paused = task.status === 'paused';
  const caption = paused
    ? `已暂停 · ${countdown ? '剩余时间' : '已用时间'}`
    : countdown ? '剩余时间' : '已用时间';
  const progress = countdown
    ? `<div class="timer-progress"><span style="width:${clamp(task.elapsed / (task.targetMinutes * 60) * 100, 0, 100)}%"></span></div>`
    : '';
  return `
    <div class="operation-head">
      <div>
        <h1 class="operation-title">${escapeHtml(task.title)}</h1>
        <div class="operation-activity"><span class="dot" style="color:${activity.color}"></span>${escapeHtml(activity.name)}</div>
      </div>
    </div>
    <div class="timer-block">
      <div class="timer-caption">${caption}</div>
      <div class="big-timer${window.innerWidth < 900 ? ' compact' : ''}" id="focusBigTimer">${formatLongClock(seconds)}</div>
      <div class="timer-sub" id="focusTimerSub">${focusTimerSubText(task)}</div>
      ${progress}
    </div>
    <div class="operation-actions">
      <button type="button" class="btn btn-primary btn-lg" data-action="focus-toggle">
        ${icon(paused ? 'play' : 'pause', 'icon-sm')} ${paused ? '继续' : '暂停'}
      </button>
      <button type="button" class="btn btn-outline btn-lg" data-action="focus-end">${icon('stop', 'icon-sm')} 结束计时</button>
    </div>
    <div class="focus-hint">${paused ? '暂停期间不计时。继续后会沿用这一次的已用时间。' : '结束计时会保存这一段，不会自动完成整个任务。'}</div>
  `;
}

function focusSetupPanelHtml(task) {
  const activity = activityTag(task.activityKey);
  const countdown = task.mode === 'countdown';
  const targetMinutes = task.targetMinutes || 45;
  const anotherRunning = chipTask()?.status === 'running' && chipTask()?.id !== task.id;
  const startLabel = anotherRunning ? '切换并开始' : '开始计时';
  const duration = countdown
    ? `
      <div class="timing-row">
        <span class="timing-label">时长</span>
        <div class="time-choices">
          ${[25, 45, 60].map((minutes) => `<button type="button" class="time-choice${targetMinutes === minutes ? ' active' : ''}" data-setup-minutes="${minutes}">${minutes} 分钟</button>`).join('')}
          <input class="minutes-input" id="setupMinutes" data-setup-field="minutes" type="text" inputmode="numeric" value="${targetMinutes}" aria-label="自定义分钟数">
          <span class="muted" style="font-size:12px">分钟</span>
        </div>
      </div>
    `
    : `<div class="field-help">从零开始累计，结束计时时保存本次已用时间。</div>`;
  return `
    <div class="operation-head">
      <div>
        <h1 class="operation-title">${escapeHtml(task.title)}</h1>
        <div class="operation-activity"><span class="dot" style="color:${activity.color}"></span>${escapeHtml(activity.name)}</div>
      </div>
    </div>
    <div class="setup-form" id="focusSetup">
      <div class="field-group">
        <label class="field-label" for="setupActivity">活动</label>
        <select class="field" id="setupActivity" data-setup-field="activityKey">${activityOptionsHtml(task.activityKey)}</select>
      </div>
      <div class="field-group">
        <label class="field-label" for="setupDescription">说明</label>
        <input class="field" id="setupDescription" data-setup-field="description" placeholder="补充说明（可选）" value="${escapeHtml(task.title)}">
      </div>
      <div class="timing-group">
        <div class="timing-row">
          <span class="timing-label">计时方式</span>
          <div class="segmented" role="group" aria-label="计时方式">
            <button type="button" class="${!countdown ? 'active' : ''}" data-setup-mode="countup">正计时</button>
            <button type="button" class="${countdown ? 'active' : ''}" data-setup-mode="countdown">倒计时</button>
          </div>
        </div>
        ${duration}
      </div>
      <div class="form-actions">
        <button type="button" class="btn btn-outline" data-action="setup-save">保存</button>
        <button type="button" class="btn btn-primary" data-action="setup-start">${icon('play', 'icon-sm')} ${startLabel}</button>
      </div>
    </div>
    <div class="focus-hint">保存只更新任务，不会开始计时。</div>
  `;
}

function focusReceiptHtml() {
  const receipt = state.receipt;
  const activity = activityTag(receipt.activityKey);
  return `
    <div class="focus-complete">
      <div class="complete-kicker">本次计时已保存</div>
      <h1 class="complete-title">${escapeHtml(receipt.title)}</h1>
      <div class="complete-duration">${formatLongClock(receipt.seconds)}</div>
      <div class="complete-activity"><span class="dot" style="color:${activity.color}"></span> ${escapeHtml(activity.name)}</div>
      <p class="complete-note">这段记录已加入今天的专注。任务仍在列表里，可以继续下一次。</p>
      <div class="operation-actions">
        <button type="button" class="btn btn-primary btn-lg" data-action="receipt-repeat">${icon('play', 'icon-sm')} 再计一次</button>
        <button type="button" class="btn btn-outline btn-lg" data-action="receipt-view">查看记录</button>
      </div>
    </div>
  `;
}

function renderFocusPage() {
  const page = document.getElementById('page-focus');
  const selected = selectedTask();
  let operation = '';
  if (state.receipt) {
    operation = focusReceiptHtml();
  } else if (selected && (selected.status === 'running' || selected.status === 'paused')) {
    operation = focusActivePanelHtml(selected);
  } else if (selected) {
    operation = focusSetupPanelHtml(selected);
  } else {
    operation = '<div class="focus-hint">还没有任务。点击顶栏的“新建”开始。</div>';
  }
  page.innerHTML = `
    <div class="focus-pad">
      ${focusSummaryHtml()}
      <div class="focus-split">
        <section class="focus-operation" id="focusOperation">${operation}</section>
        <aside class="task-sidebar" aria-label="任务">
          <div class="task-heading"><span>任务</span><span class="task-heading-count">${tasks.length}</span></div>
          <div class="task-list" id="focusTaskList">${taskRowsHtml()}</div>
        </aside>
      </div>
    </div>
  `;
}

function heatmapHtml() {
  const rangeStart = addDays(startOfWeek(TODAY), -52 * 7);
  const rangeEnd = addDays(rangeStart, 53 * 7 - 1);
  const weeks = [];
  for (let week = 0; week < 53; week += 1) {
    const days = [];
    for (let weekday = 0; weekday < 7; weekday += 1) {
      const date = addDays(rangeStart, week * 7 + weekday);
      const key = dateKey(date);
      const future = date > TODAY;
      const seconds = focusSecondsForDate(key);
      const level = monthHeatLevel(seconds);
      const selected = key === state.recordDate;
      const tooltip = future
        ? `${date.getFullYear()}年${date.getMonth() + 1}月${date.getDate()}日 · 尚未到来`
        : `${date.getFullYear()}年${date.getMonth() + 1}月${date.getDate()}日 · ${seconds > 0 ? formatShortDuration(seconds) : '无记录'}`;
      if (future) {
        days.push(`<span class="heat-cell future" title="${escapeHtml(tooltip)}"></span>`);
      } else {
        days.push(`<button type="button" class="heat-cell level-${level}${selected ? ' selected' : ''}" data-heat-date="${key}" title="${escapeHtml(tooltip)}" aria-label="${escapeHtml(tooltip)}"></button>`);
      }
    }
    weeks.push(`<div class="heatmap-week">${days.join('')}</div>`);
  }
  const months = [];
  let cursor = new Date(rangeStart.getFullYear(), rangeStart.getMonth(), 1);
  while (cursor <= rangeEnd) {
    const monthStart = new Date(cursor.getFullYear(), cursor.getMonth(), 1);
    const clamped = monthStart < rangeStart ? rangeStart : monthStart;
    if (clamped <= rangeEnd) {
      const weekIndex = Math.floor((clamped - rangeStart) / (7 * 86400000));
      months.push(`<span class="heatmap-month" style="left:${weekIndex / 53 * 100}%">${clamped.getMonth() + 1}月</span>`);
    }
    cursor = new Date(cursor.getFullYear(), cursor.getMonth() + 1, 1);
  }
  return `
    <section class="heatmap-section">
      <div class="heatmap-months">${months.join('')}</div>
      <div class="heatmap-wrap"><div class="heatmap-grid">${weeks.join('')}</div></div>
      <div class="heatmap-foot">
        <span class="heatmap-range">${rangeStart.getFullYear()}年${rangeStart.getMonth() + 1}月 – ${rangeEnd.getFullYear()}年${rangeEnd.getMonth() + 1}月</span>
        <span class="legend">少 ${[0, 1, 2, 3, 4].map((level) => `<span class="heat-cell level-${level}"></span>`).join('')} 多</span>
      </div>
    </section>
  `;
}

function recordRowHtml(record) {
  const status = record.running ? '计时中' : record.paused ? '已暂停' : '记录';
  const endLabel = record.running
    ? '进行中'
    : minutesToLabel(record.start + record.seconds / 60);
  const open = state.expandedRecord === record.id;
  return `
    <div class="record-row${open ? ' open' : ''}${record.running ? ' record-running' : ''}" data-record-row="${record.id}" data-search="${escapeHtml(`${record.title} ${record.activity} ${status}`.toLowerCase())}">
      <button type="button" class="record-row-main" data-action="toggle-record" data-record="${record.id}" aria-expanded="${open}">
        <span class="record-row-main-text">
          <span class="record-row-title-line">
            <span class="record-row-title">${escapeHtml(record.title)}</span>
          </span>
          <span class="record-row-meta">
            <span class="record-row-activity"><span class="dot" style="color:${record.color}"></span>${escapeHtml(record.activity)}</span>
            <span>${formatRecordRange(record)}</span>
            <span>${status}</span>
          </span>
        </span>
        <span class="record-row-duration"${record.running ? ` data-live-record="${record.taskId}"` : ''}>${formatShortDuration(record.seconds)}</span>
        <span class="record-row-chevron">${icon('chevron-down', 'icon-sm')}</span>
      </button>
      <div class="record-row-details">
        <div><strong>开始</strong>${minutesToLabel(record.start)}</div>
        <div><strong>结束</strong>${record.running ? '进行中' : record.paused ? endLabel : endLabel}</div>
        <div><strong>活动</strong>${escapeHtml(record.activity)}</div>
      </div>
    </div>
  `;
}

function renderRecordsPage() {
  const page = document.getElementById('page-records');
  const scrollTop = page.scrollTop;
  const selected = parseKey(state.recordDate);
  const records = recordsForDate(state.recordDate)
    .slice()
    .sort((left, right) => Number(right.running) - Number(left.running) || right.start - left.start);
  const focus = focusSecondsForDate(state.recordDate);
  const notes = notesForDate(state.recordDate);
  const nextDisabled = state.recordDate >= TODAY_KEY;
  const title = `${selected.getMonth() + 1}月${selected.getDate()}日`;
  page.innerHTML = `
    <div class="page-pad records-page">
      <div class="page-head">
        <div>
          <h1 class="page-title">记录</h1>
          <p class="page-kicker">按日回看真实投入</p>
        </div>
        <button type="button" class="btn btn-ghost btn-sm" data-action="export-records">${icon('download', 'icon-sm')} 导出 CSV</button>
      </div>
      ${heatmapHtml()}
      <div class="record-day-bar">
        <div class="record-day-nav">
          <button type="button" class="icon-btn sm" data-action="record-prev" aria-label="前一天">${icon('chevron-left', 'icon-sm')}</button>
          <div class="record-date-title">${title}</div>
          <div class="record-date-weekday">${dayName(selected)}</div>
          <button type="button" class="icon-btn sm" data-action="record-next" aria-label="后一天"${nextDisabled ? ' disabled' : ''}>${icon('chevron-right', 'icon-sm')}</button>
          ${state.recordDate !== TODAY_KEY ? '<button type="button" class="btn btn-ghost btn-sm" data-action="record-today">今天</button>' : ''}
        </div>
        <div class="record-day-total">
          <span class="record-total-value"${state.recordDate === TODAY_KEY ? ' data-live-today="short"' : ''}>${formatShortDuration(focus)}</span>
          <span class="record-total-label">当日专注</span>
        </div>
      </div>
      <div class="record-list-tools">
        <span class="record-count" id="recordListCount">${records.length} 条计时记录</span>
        <div class="record-tools-right">
          <label class="search-box">
            ${icon('search', 'icon-sm')}
            <input id="recordSearch" data-record-search type="search" placeholder="搜索当日记录" value="${escapeHtml(state.recordSearch)}" autocomplete="off">
          </label>
        </div>
      </div>
      <div class="record-rows" id="recordRows">
        ${records.map(recordRowHtml).join('')}
        ${records.length === 0 ? `<div class="record-empty">这一天还没有记录。<button type="button" class="btn btn-ghost btn-sm" data-action="new-record">记录时间</button></div>` : ''}
      </div>
      <div class="record-empty" id="recordNoMatch" hidden>没有匹配的记录。<button type="button" class="btn btn-ghost btn-sm" data-action="clear-record-search">清除搜索</button></div>
      ${notes.length > 0 ? `
        <section class="record-notes">
          <div class="section-heading" style="margin-bottom:4px">随手记</div>
          ${notes.map((note) => `
            <div class="record-note">
              <div class="record-note-time">${escapeHtml(note.time)}</div>
              <div class="record-note-text">${escapeHtml(note.text)}</div>
            </div>
          `).join('')}
        </section>
      ` : ''}
    </div>
  `;
  page.scrollTop = scrollTop;
  applyRecordSearch();
}

function analysisDays(period) {
  const days = [];
  for (let offset = period - 1; offset >= 0; offset -= 1) {
    const date = addDays(TODAY, -offset);
    const key = dateKey(date);
    days.push({
      date,
      key,
      focus: focusSecondsForDate(key),
      totals: classTotalsForDate(key)
    });
  }
  return days;
}

function classTotalsForDate(key) {
  const totals = Object.fromEntries(CLASSES.map((item) => [item.key, 0]));
  recordsForDate(key).forEach((record) => {
    const className = CLASSES.some((item) => item.key === record.className)
      ? record.className
      : 'legacy';
    totals[className] += Math.max(0, record.seconds);
  });
  return totals;
}

function formatAxisLabel(seconds) {
  const value = Math.max(0, seconds);
  if (value >= 3600) {
    const hours = value / 3600;
    return `${Number(hours.toFixed(1))} 时`;
  }
  if (value >= 60) return `${Math.round(value / 60)} 分`;
  return `${value} 秒`;
}

function trendChartHtml(days) {
  const peak = Math.max(...days.map((day) => day.focus), 0);
  const top = peak <= 0 ? 1800 : Math.ceil(peak / 1800) * 1800;
  const bars = days.map((day) => {
    const stackHeight = day.focus > 0 ? Math.max(day.focus / top * 100, 2) : 0;
    const segments = CLASSES.map((item) => {
      const seconds = day.totals[item.key];
      if (seconds <= 0 || day.focus <= 0) return '';
      return `<span class="trend-segment" style="height:${seconds / day.focus * 100}%;background:${item.color}"></span>`;
    }).join('');
    const title = `${day.date.getMonth() + 1}月${day.date.getDate()}日 · ${day.focus > 0 ? formatShortDuration(day.focus) : '无记录'}`;
    return `
      <button type="button" class="trend-bar${day.focus === 0 ? ' empty' : ''}${day.key === TODAY_KEY ? ' today' : ''}" data-action="analysis-open-day" data-analysis-date="${day.key}" title="${escapeHtml(title)}" aria-label="${escapeHtml(title)}">
        ${day.focus > 0 ? `<span class="trend-stack" style="height:${stackHeight}%">${segments}</span>` : ''}
      </button>
    `;
  }).join('');
  const labelIndices = [0, Math.floor((days.length - 1) / 2), days.length - 1];
  return `
    <div class="trend-chart">
      <div class="trend-scale" aria-hidden="true">
        <span>${formatAxisLabel(top)}</span>
        <span>${formatAxisLabel(top / 2)}</span>
        <span>0</span>
      </div>
      <div class="trend-main">
        <div class="trend-plot">
          <div class="trend-gridline" style="top:0"></div>
          <div class="trend-gridline" style="top:50%"></div>
          <div class="trend-gridline" style="top:100%"></div>
          <div class="trend-bars">${bars}</div>
        </div>
        <div class="trend-axis">
          ${labelIndices.map((index) => `<span>${days[index].date.getMonth() + 1}/${days[index].date.getDate()}</span>`).join('')}
        </div>
      </div>
    </div>
    <div class="trend-legend">
      ${CLASSES.map((item) => `<span><span class="dot" style="color:${item.color}"></span>${item.label}</span>`).join('')}
    </div>
  `;
}

function compositionBarHtml(totals, total) {
  const segments = CLASSES.map((item) => {
    const seconds = totals[item.key];
    if (seconds <= 0 || total <= 0) return '';
    return `<span style="width:${seconds / total * 100}%;background:${item.color}"></span>`;
  }).join('');
  return `<span class="composition-bar">${segments || '<span class="composition-empty"></span>'}</span>`;
}

function analysisBreakdownHtml(totals) {
  return `
    <div class="analysis-breakdown">
      ${CLASSES.map((item) => `
        <div>
          <span class="analysis-breakdown-label"><span class="dot" style="color:${item.color}"></span>${item.label}</span>
          <span class="analysis-breakdown-value">${totals[item.key] > 0 ? formatLongClock(totals[item.key]) : '—'}</span>
        </div>
      `).join('')}
    </div>
  `;
}

function analysisRowHtml(day) {
  const open = state.expandedAnalysisDay === day.key;
  const label = `${day.date.getMonth() + 1}月${day.date.getDate()}日`;
  const weekday = dayName(day.date);
  return `
    <div class="analysis-row${open ? ' open' : ''}" data-analysis-row="${day.key}">
      <button type="button" class="analysis-row-main" data-action="toggle-analysis-day" data-analysis-date="${day.key}" aria-expanded="${open}">
        <span class="analysis-row-date">${day.key === TODAY_KEY ? '<span class="today-pill">今天</span>' : ''}${label}<span class="analysis-row-weekday">${weekday}</span></span>
        <span class="analysis-row-focus">${formatLongClock(day.focus)}</span>
        ${compositionBarHtml(day.totals, day.focus)}
        <span class="analysis-row-chevron">${icon('chevron-down', 'icon-sm')}</span>
      </button>
      <div class="analysis-row-details">
        ${analysisBreakdownHtml(day.totals)}
        <button type="button" class="btn btn-ghost btn-sm analysis-open-link" data-action="analysis-open-day" data-analysis-date="${day.key}">查看当天记录 ${icon('arrow-right', 'icon-sm')}</button>
      </div>
    </div>
  `;
}

function habitAnalysisHtml() {
  const days = analysisDays(state.analysisPeriod);
  const habits = settingsTags
    .map((tag) => ({
      tag,
      active: days.map((day) => recordsForDate(day.key).some((record) => record.activityKey === tag.id))
    }))
    .map((habit) => ({
      ...habit,
      count: habit.active.filter(Boolean).length
    }))
    .sort((left, right) => right.count - left.count)
    .slice(0, 4);
  return `
    <div class="analysis-section">
      <div class="analysis-toolbar">
        <div class="section-heading">坚持</div>
        <div class="segmented" role="group" aria-label="统计范围">
          ${[[7, '7 天'], [30, '30 天'], [90, '90 天']].map(([daysCount, label]) => `
            <button type="button" class="${state.analysisPeriod === daysCount ? 'active' : ''}" data-analysis-period="${daysCount}">${label}</button>
          `).join('')}
        </div>
      </div>
      <div class="habit-list">
        ${habits.map((habit) => `
          <div class="habit-row">
            <div class="habit-name"><span class="dot" style="color:${habit.tag.color}"></span>${escapeHtml(habit.tag.name)}</div>
            <div class="habit-count">${habit.count} / ${days.length} 天</div>
            <div class="habit-days">
              ${habit.active.map((active, index) => `<span class="habit-day${active ? ' active' : ''}" style="${active ? `background:${habit.tag.color}` : ''}" title="${days[index].date.getMonth() + 1}月${days[index].date.getDate()}日"></span>`).join('')}
            </div>
          </div>
        `).join('')}
      </div>
      <div class="analysis-note">这里展示最近一段时间里，各个活动实际出现的天数。它来自记录，不改变日历里的打卡。</div>
    </div>
  `;
}

function renderAnalysisPage() {
  const page = document.getElementById('page-analysis');
  const days = analysisDays(state.analysisPeriod);
  const total = days.reduce((sum, day) => sum + day.focus, 0);
  const average = Math.floor(total / days.length);
  const activeDays = days.filter((day) => day.focus > 0).length;
  const range = days.length > 0
    ? `${days[0].date.getMonth() + 1}月${days[0].date.getDate()}日 – ${days[days.length - 1].date.getMonth() + 1}月${days[days.length - 1].date.getDate()}日`
    : '';
  page.innerHTML = `
    <div class="page-pad analysis-pad">
      <div class="page-head">
        <div>
          <h1 class="page-title">分析</h1>
          <p class="page-kicker">看趋势与分布</p>
        </div>
        <div class="segmented" role="group" aria-label="分析范围">
          <button type="button" class="${state.analysisScope === 'time' ? 'active' : ''}" data-analysis-scope="time">计时</button>
          <button type="button" class="${state.analysisScope === 'habits' ? 'active' : ''}" data-analysis-scope="habits">坚持</button>
        </div>
      </div>
      ${state.analysisScope === 'habits' ? habitAnalysisHtml() : `
        <section class="analysis-section">
          <div class="analysis-summary">
            <div class="analysis-metric"><span class="analysis-metric-label">专注时长</span><strong>${formatShortDuration(total)}</strong></div>
            <div class="analysis-metric"><span class="analysis-metric-label">日均专注</span><strong>${formatShortDuration(average)}</strong></div>
            <div class="analysis-metric"><span class="analysis-metric-label">活跃天数</span><strong>${activeDays} 天</strong></div>
          </div>
          <div class="analysis-toolbar">
            <div>
              <div class="section-heading">每日专注</div>
              <div class="analysis-range">${range}</div>
            </div>
            <div class="segmented" role="group" aria-label="统计范围">
              ${[[7, '7 天'], [30, '30 天'], [90, '90 天']].map(([daysCount, label]) => `
                <button type="button" class="${state.analysisPeriod === daysCount ? 'active' : ''}" data-analysis-period="${daysCount}">${label}</button>
              `).join('')}
            </div>
          </div>
          ${trendChartHtml(days)}
        </section>
        <section class="analysis-section analysis-daily">
          <div class="analysis-toolbar">
            <div class="section-heading">每日明细</div>
            <div class="analysis-range">点击任意一天展开分类</div>
          </div>
          <div class="analysis-table">
            <div class="analysis-table-head">
              <span>日期</span><span>专注</span><span>构成</span><span></span>
            </div>
            ${days.slice().reverse().map(analysisRowHtml).join('')}
          </div>
        </section>
      `}
    </div>
  `;
}

function classificationLabel(className) {
  return CLASSES.find((item) => item.key === className)?.label || '未分类';
}

function tagFormHtml() {
  const editor = state.tagEditor;
  return `
    <div class="tag-form" id="tagForm">
      <div class="field-group">
        <label class="field-label" for="tagName">名称</label>
        <input class="field" id="tagName" data-tag-field="name" value="${escapeHtml(editor.name)}" placeholder="活动名称" autocomplete="off">
      </div>
      <div class="dialog-split">
        <div class="field-group">
          <label class="field-label" for="tagClass">分类</label>
          <select class="field" id="tagClass" data-tag-field="className">
            ${CLASSES.map((item) => `<option value="${item.key}"${editor.className === item.key ? ' selected' : ''}>${item.label}</option>`).join('')}
          </select>
        </div>
        <div class="field-group">
          <label class="field-label" for="tagColor">颜色</label>
          <div class="color-control">
            <input id="tagColor" type="color" data-tag-field="color" value="${escapeHtml(editor.color)}">
            <span id="tagColorValue">${escapeHtml(editor.color.toUpperCase())}</span>
          </div>
        </div>
      </div>
      <div class="form-actions">
        <button type="button" class="btn btn-ghost" data-action="tag-cancel">取消</button>
        <button type="button" class="btn btn-primary" data-action="tag-save">${editor.id ? '保存' : '添加'}</button>
      </div>
    </div>
  `;
}

function settingsTagRowHtml(tag) {
  return `
    <div class="settings-tag-row">
      <div class="settings-tag-name"><span class="dot" style="color:${tag.color}"></span><span>${escapeHtml(tag.name)}</span><span class="muted" style="font-size:12px">${classificationLabel(tag.className)}</span></div>
      <div class="settings-tag-row-actions">
        <button type="button" class="icon-btn sm" data-action="tag-edit" data-tag-id="${escapeHtml(tag.id)}" aria-label="编辑 ${escapeHtml(tag.name)}">${icon('pencil', 'icon-sm')}</button>
      </div>
    </div>
  `;
}

function renderSettingsPage() {
  const page = document.getElementById('page-settings');
  page.innerHTML = `
    <div class="page-pad settings-pad">
      <div class="page-head">
        <div>
          <h1 class="page-title">设置</h1>
          <p class="page-kicker">所有数据都保存在这台设备上</p>
        </div>
      </div>
      <div class="settings-grid">
        <div class="settings-column">
          <section class="settings-section">
            <div class="settings-section-head"><div class="section-heading">计时</div></div>
            <div class="settings-row">
              <div class="settings-row-label"><strong>时钟置顶</strong><span>让猫钟显示在其他窗口上方</span></div>
              <button type="button" class="switch${state.pinClock ? ' on' : ''}" role="switch" aria-checked="${state.pinClock}" data-action="setting-toggle" data-setting="pinClock" aria-label="时钟置顶"></button>
            </div>
            <div class="settings-row">
              <div class="settings-row-label"><strong>完成提示音</strong><span>计时结束时播放提示</span></div>
              <button type="button" class="switch${state.completionSound ? ' on' : ''}" role="switch" aria-checked="${state.completionSound}" data-action="setting-toggle" data-setting="completionSound" aria-label="完成提示音"></button>
            </div>
            <div class="settings-row">
              <div class="settings-row-label"><strong>每日目标</strong><span>用于今日进度</span></div>
              <div class="goal-control"><input class="field goal-input" type="text" inputmode="numeric" value="${escapeHtml(state.dailyGoal)}" data-setting-goal aria-label="每日目标分钟数"><span>分钟</span></div>
            </div>
          </section>
          <section class="settings-section">
            <div class="settings-section-head"><div class="section-heading">应用</div></div>
            <div class="settings-row">
              <div class="settings-row-label"><strong>Force 0.1.9</strong><span>本地优先的桌面日历与计时器</span></div>
              <button type="button" class="btn btn-outline btn-sm" data-action="check-updates">检查更新</button>
            </div>
            <div class="settings-row">
              <div class="settings-row-label"><strong>本地数据</strong><span>记录、任务和标签只保存在这台设备</span></div>
              <button type="button" class="btn btn-outline btn-sm" data-action="open-data-folder">打开文件夹</button>
            </div>
            <div class="settings-row">
              <div class="settings-row-label"><strong>退出 Force</strong><span>计时状态会保留，下次打开继续</span></div>
              <button type="button" class="btn btn-ghost btn-sm btn-danger" data-action="quit-app">退出</button>
            </div>
          </section>
        </div>
        <section class="settings-section">
          <div class="settings-section-head">
            <div class="section-heading">活动</div>
            <button type="button" class="btn btn-outline btn-sm" data-action="tag-new">${icon('plus', 'icon-sm')} 新标签</button>
          </div>
          ${state.tagEditor ? tagFormHtml() : ''}
          <div class="settings-tag-list" id="settingsTagList">
            ${settingsTags.map(settingsTagRowHtml).join('')}
          </div>
        </section>
      </div>
    </div>
  `;
}

function createField(name, value, placeholder = '', type = 'text') {
  return `<input class="field" data-create-field="${name}" type="${type}" value="${escapeHtml(value)}" placeholder="${escapeHtml(placeholder)}" autocomplete="off">`;
}

function createActivityOptions(selectedKey) {
  return `
    <option value="">选择活动</option>
    ${settingsTags.map((tag) => `<option value="${escapeHtml(tag.id)}"${tag.id === selectedKey ? ' selected' : ''}>${escapeHtml(tag.name)}</option>`).join('')}
  `;
}

function createTaskFormHtml(draft) {
  const countdown = draft.mode === 'countdown';
  return `
    <div class="dialog-form">
      <div class="field-group">
        <label class="field-label" for="createTaskActivity">活动</label>
        <select class="field" id="createTaskActivity" data-create-field="activityKey">${createActivityOptions(draft.activityKey)}</select>
      </div>
      <div class="field-group">
        <label class="field-label" for="createTaskDescription">说明</label>
        <input class="field" id="createTaskDescription" data-create-field="description" placeholder="补充说明（可选）" value="${escapeHtml(draft.description)}" autocomplete="off">
        <div class="field-help">留空时，使用活动名称。</div>
      </div>
      <div class="timing-group">
        <div class="timing-row">
          <span class="timing-label">计时方式</span>
          <div class="segmented" role="group" aria-label="计时方式">
            <button type="button" class="${!countdown ? 'active' : ''}" data-action="create-mode" data-mode="countup">正计时</button>
            <button type="button" class="${countdown ? 'active' : ''}" data-action="create-mode" data-mode="countdown">倒计时</button>
          </div>
        </div>
        ${countdown ? `
          <div class="timing-row">
            <span class="timing-label">时长</span>
            <div class="time-choices">
              ${[25, 45, 60].map((minutes) => `<button type="button" class="time-choice${String(minutes) === String(draft.minutes) ? ' active' : ''}" data-action="create-minutes" data-minutes="${minutes}">${minutes} 分钟</button>`).join('')}
              <input class="minutes-input" data-create-field="minutes" type="text" inputmode="numeric" value="${escapeHtml(draft.minutes)}" aria-label="自定义分钟数">
              <span class="muted" style="font-size:12px">分钟</span>
            </div>
          </div>
        ` : '<div class="field-help">从零开始累计，手动结束计时。</div>'}
      </div>
    </div>
  `;
}

function createPlanFormHtml(draft) {
  return `
    <div class="dialog-form">
      <div class="field-group">
        <label class="field-label" for="planTitle">标题</label>
        <input class="field" id="planTitle" data-create-field="title" value="${escapeHtml(draft.title)}" placeholder="要做什么？" autocomplete="off">
      </div>
      <div class="dialog-split">
        <div class="field-group">
          <label class="field-label" for="planActivity">活动</label>
          <select class="field" id="planActivity" data-create-field="activityKey">${createActivityOptions(draft.activityKey)}</select>
        </div>
        <div class="field-group">
          <label class="field-label" for="planDate">日期</label>
          <input class="field" id="planDate" data-create-field="date" type="date" value="${escapeHtml(draft.date)}">
        </div>
      </div>
      <div class="time-split">
        <div class="field-group">
          <label class="field-label" for="planStart">开始</label>
          <input class="field" id="planStart" data-create-field="start" type="time" value="${escapeHtml(draft.start)}">
        </div>
        <div class="field-group">
          <label class="field-label" for="planEnd">结束</label>
          <input class="field" id="planEnd" data-create-field="end" type="time" value="${escapeHtml(draft.end)}">
        </div>
      </div>
      <div class="field-group">
        <label class="field-label" for="planNote">备注（可选）</label>
        <textarea class="field" id="planNote" data-create-field="note" placeholder="补充一点上下文">${escapeHtml(draft.note)}</textarea>
      </div>
    </div>
  `;
}

function createRecordFormHtml(draft) {
  return `
    <div class="dialog-form">
      <div class="field-group">
        <label class="field-label" for="recordActivity">活动</label>
        <select class="field" id="recordActivity" data-create-field="activityKey">${createActivityOptions(draft.activityKey)}</select>
      </div>
      <div class="field-group">
        <label class="field-label" for="recordDescription">说明</label>
        <input class="field" id="recordDescription" data-create-field="description" placeholder="补充说明（可选）" value="${escapeHtml(draft.description)}" autocomplete="off">
      </div>
      <div class="dialog-split">
        <div class="field-group">
          <label class="field-label" for="recordDate">日期</label>
          <input class="field" id="recordDate" data-create-field="date" type="date" value="${escapeHtml(draft.date)}">
        </div>
        <div class="field-group">
          <label class="field-label">时间</label>
          <div class="time-split">
            <input class="field" data-create-field="start" type="time" value="${escapeHtml(draft.start)}" aria-label="开始时间">
            <input class="field" data-create-field="end" type="time" value="${escapeHtml(draft.end)}" aria-label="结束时间">
          </div>
        </div>
      </div>
      <div class="field-group">
        <label class="field-label" for="recordNote">备注（可选）</label>
        <textarea class="field" id="recordNote" data-create-field="note" placeholder="补充一点上下文">${escapeHtml(draft.note)}</textarea>
      </div>
    </div>
  `;
}

function createNoteFormHtml(draft) {
  return `
    <div class="dialog-form">
      <div class="dialog-split">
        <div class="field-group">
          <label class="field-label" for="noteDate">日期</label>
          <input class="field" id="noteDate" data-create-field="date" type="date" value="${escapeHtml(draft.date)}">
        </div>
        <div class="field-group">
          <label class="field-label" for="noteTime">时间</label>
          <input class="field" id="noteTime" data-create-field="time" type="time" value="${escapeHtml(draft.time)}">
        </div>
      </div>
      <div class="field-group">
        <label class="field-label" for="noteText">内容</label>
        <textarea class="field" id="noteText" data-create-field="text" placeholder="写下此刻的想法">${escapeHtml(draft.text)}</textarea>
      </div>
    </div>
  `;
}

function renderModal() {
  const root = document.getElementById('modalRoot');
  if (!state.modal) {
    root.innerHTML = '';
    return;
  }
  const tab = state.createTab;
  const drafts = state.createDrafts;
  const intros = {
    task: '从一项活动开始。可以立即计时，也可以先保存。',
    plan: '把一件事放进某一天的具体时段。',
    record: '补记一段已经完成的时间。',
    note: '留下此刻的想法，不占用专注时间。'
  };
  const labels = { task: '任务', plan: '安排', record: '补记', note: '随手记' };
  const tabs = ['task', 'plan', 'record', 'note'];
  let form = '';
  let footer = '';
  if (tab === 'task') {
    form = createTaskFormHtml(drafts.task);
    footer = `
      <button type="button" class="btn btn-ghost" data-action="modal-cancel">取消</button>
      <button type="button" class="btn btn-outline" data-action="create-save-task">保存任务</button>
      <button type="button" class="btn btn-primary" data-action="create-start-task">${icon('play', 'icon-sm')} 开始计时</button>
    `;
  } else if (tab === 'plan') {
    form = createPlanFormHtml(drafts.plan);
    footer = `
      <button type="button" class="btn btn-ghost" data-action="modal-cancel">取消</button>
      <button type="button" class="btn btn-primary" data-action="create-save">保存安排</button>
    `;
  } else if (tab === 'record') {
    form = createRecordFormHtml(drafts.record);
    footer = `
      <button type="button" class="btn btn-ghost" data-action="modal-cancel">取消</button>
      <button type="button" class="btn btn-primary" data-action="create-save">保存记录</button>
    `;
  } else {
    form = createNoteFormHtml(drafts.note);
    footer = `
      <button type="button" class="btn btn-ghost" data-action="modal-cancel">取消</button>
      <button type="button" class="btn btn-primary" data-action="create-save">保存随手记</button>
    `;
  }
  root.innerHTML = `
    <div class="modal-overlay">
      <div class="create-dialog" role="dialog" aria-modal="true" aria-labelledby="createTitle">
        <div class="dialog-head">
          <div class="dialog-title" id="createTitle">新建</div>
          <button type="button" class="icon-btn sm" data-action="modal-close" aria-label="关闭">${icon('x')}</button>
        </div>
        <div class="dialog-tabs" role="tablist" aria-label="新建类型">
          ${tabs.map((name) => `<button type="button" class="dialog-tab${tab === name ? ' active' : ''}" role="tab" aria-selected="${tab === name}" data-action="create-tab" data-tab="${name}">${labels[name]}</button>`).join('')}
        </div>
        <div class="dialog-body">
          <div class="dialog-intro">${intros[tab]}</div>
          ${form}
        </div>
        <div class="dialog-error-slot" id="createError">${escapeHtml(state.createError)}</div>
        <div class="dialog-foot">${footer}</div>
      </div>
    </div>
  `;
}
