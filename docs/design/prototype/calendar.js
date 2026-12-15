function calendarToolbar(title, subtitle) {
  const scales = [
    ['day', '日'],
    ['week', '周'],
    ['month', '月'],
    ['year', '年']
  ];
  return `
    <div class="calendar-toolbar">
      <div class="calendar-title-group">
        <div class="calendar-title">${escapeHtml(title)}</div>
        ${subtitle ? `<div class="calendar-subtitle">${escapeHtml(subtitle)}</div>` : ''}
      </div>
      <div class="segmented calendar-scale" role="group" aria-label="日历范围">
        ${scales.map(([value, label]) => `
          <button type="button" class="${state.calView === value ? 'active' : ''}" data-cal-scale="${value}">${label}</button>
        `).join('')}
      </div>
      <div class="calendar-tools">
        <div class="date-nav" role="group" aria-label="日期导航">
          <button type="button" data-cal-nav="-1" aria-label="${state.calView === 'day' ? '前一天' : state.calView === 'week' ? '上一周' : state.calView === 'year' ? '上一年' : '上个月'}">${icon('chevron-left', 'icon-sm')}</button>
          <button type="button" class="today" data-action="calendar-today">今天</button>
          <button type="button" data-cal-nav="1" aria-label="${state.calView === 'day' ? '后一天' : state.calView === 'week' ? '下一周' : state.calView === 'year' ? '下一年' : '下个月'}">${icon('chevron-right', 'icon-sm')}</button>
        </div>
      </div>
    </div>
  `;
}

function renderCalendarPage() {
  const page = document.getElementById('page-calendar');
  let html = '';
  if (state.calView === 'month') {
    html = renderMonthView();
  } else if (state.calView === 'day') {
    html = renderDayView();
  } else if (state.calView === 'week') {
    html = renderWeekView();
  } else {
    html = renderYearView();
  }
  page.innerHTML = html;

  if (state.calView === 'day') {
    const timeline = page.querySelector('.day-timeline');
    if (timeline) {
      timeline.scrollTop = state.calTimelineScroll ?? Math.max(0, (MOCK_NOW_MINUTES - DAY_START_MIN) / 60 * DAY_HOUR_PX - 150);
    }
  }
  if (state.calView === 'week') {
    const scroller = page.querySelector('.week-scroll');
    if (scroller) {
      scroller.scrollTop = state.calTimelineScroll ?? Math.max(0, (MOCK_NOW_MINUTES - DAY_START_MIN) / 60 * WEEK_HOUR_PX - 130);
    }
  }
  state.calTimelineScroll = null;
  setupTimelineInteractions();
}

function monthTitleData(date) {
  const first = new Date(date.getFullYear(), date.getMonth(), 1);
  const last = new Date(date.getFullYear(), date.getMonth() + 1, 0);
  const monthDays = last.getDate();
  let total = 0;
  for (let day = 1; day <= monthDays; day += 1) {
    total += focusSecondsForDate(dateKey(new Date(date.getFullYear(), date.getMonth(), day)));
  }
  return { first, last, total };
}

function cellEntries(key) {
  const entries = [];
  recordsForDate(key).forEach((record) => {
    const status = record.running ? '计时' : record.paused ? '暂停' : '记录';
    const priority = record.running ? 0 : record.paused ? 2 : 3;
    entries.push({
      kind: 'record',
      title: record.title,
      activity: record.activity,
      color: record.color,
      status,
      start: record.start,
      priority,
      running: Boolean(record.running)
    });
  });
  plansForDate(key).forEach((plan) => {
    const pending = plan.status === '待办';
    entries.push({
      kind: 'plan',
      title: plan.title,
      activity: plan.activity,
      color: plan.color,
      status: plan.status,
      start: plan.start,
      priority: pending ? 1 : 4,
      running: false
    });
  });
  entries.sort((left, right) => left.priority - right.priority || left.start - right.start);
  return entries;
}

function renderMonthView() {
  const date = parseKey(state.calDate);
  const { first, last, total } = monthTitleData(date);
  const gridStart = startOfWeek(first);
  const leading = Math.round((first - gridStart) / 86400000);
  const weeks = Math.ceil((leading + last.getDate()) / 7);
  const cells = [];
  for (let index = 0; index < weeks * 7; index += 1) {
    const day = addDays(gridStart, index);
    const key = dateKey(day);
    const outside = day.getMonth() !== date.getMonth();
    const entries = cellEntries(key).slice(0, 2);
    const more = Math.max(0, cellEntries(key).length - entries.length);
    const focus = focusSecondsForDate(key);
    const selected = state.dayDrawer && key === state.calDate;
    const totalHtml = focus > 0
      ? `<span class="month-total"${key === TODAY_KEY ? ' data-live-today="short"' : ''}>${escapeHtml(formatShortDuration(focus))}</span>`
      : '';
    cells.push(`
      <button type="button" class="month-cell${outside ? ' outside' : ''}${key === TODAY_KEY ? ' today' : ''}${selected ? ' selected' : ''}" data-day-cell="${key}" aria-label="${escapeHtml(`${day.getMonth() + 1}月${day.getDate()}日 ${dayName(day)}${focus ? `，专注 ${formatShortDuration(focus)}` : ''}`)}">
        <span class="month-cell-head">
          <span class="month-day">${day.getDate()}</span>
          ${totalHtml}
        </span>
        <span class="month-entries">
          ${entries.map((entry) => `
            <span class="month-entry${entry.running ? ' running' : ''}" title="${escapeHtml(`${entry.title} · ${entry.status}`)}">
              <span class="month-entry-mark" style="color:${entry.color}"></span>
              <span class="month-entry-title">${escapeHtml(entry.title)}</span>
              <span class="month-entry-status">${entry.status}</span>
            </span>
          `).join('')}
        </span>
        ${more ? `<span class="month-more">+${more}</span>` : ''}
      </button>
    `);
  }
  return `
    <div class="calendar-pad">
      ${calendarToolbar(`${date.getFullYear()}年${date.getMonth() + 1}月`, total > 0 ? `专注 ${formatShortDuration(total)}` : '')}
      <div class="weekday-row" aria-hidden="true">
        <span>周一</span><span>周二</span><span>周三</span><span>周四</span><span>周五</span><span>周六</span><span>周日</span>
      </div>
      <div class="month-grid" style="--weeks:${weeks}" aria-label="月历">
        ${cells.join('')}
      </div>
    </div>
  `;
}

function formatRecordRange(record) {
  const end = record.start + record.seconds / 60;
  if (record.running) {
    return `${minutesToLabel(record.start)}–现在`;
  }
  return formatRange(record.start, end);
}

function timelineItemsForDate(key) {
  const items = [];
  recordsForDate(key).forEach((record) => {
    items.push({
      kind: record.running ? 'running' : record.paused ? 'paused' : 'record',
      title: record.title,
      activity: record.activity,
      color: record.color,
      start: record.start,
      end: record.start + record.seconds / 60,
      meta: `${record.running ? '计时中' : record.paused ? '已暂停' : '记录'} · ${record.activity}`
    });
  });
  plansForDate(key).forEach((plan) => {
    items.push({
      kind: 'plan',
      title: plan.title,
      activity: plan.activity,
      color: plan.color,
      start: plan.start,
      end: plan.start + plan.seconds / 60,
      meta: `${plan.status} · ${plan.activity}`
    });
  });
  return items;
}

function timelineBlocksForDate(key, hourHeight, weekMode = false) {
  const { dayStart = DAY_START_MIN, dayEnd = DAY_END_MIN } = {};
  const blocks = [];
  timelineItemsForDate(key).forEach((item) => {
    const clippedStart = clamp(item.start, dayStart, dayEnd);
    const clippedEnd = clamp(item.end, clippedStart, dayEnd);
    if (clippedEnd <= clippedStart) return;
    const top = (clippedStart - dayStart) / 60 * hourHeight;
    const height = Math.max(22, (clippedEnd - clippedStart) / 60 * hourHeight);
    blocks.push(`
      <div class="timeline-block ${item.kind}" style="top:${top}px;height:${height}px;border-left-color:${item.color}" title="${escapeHtml(`${item.title} · ${item.meta}`)}">
        <div class="timeline-block-title">${escapeHtml(item.title)}</div>
        <div class="timeline-block-meta">${escapeHtml(weekMode ? item.meta : `${minutesToLabel(item.start)}–${minutesToLabel(item.end)} · ${item.meta}`)}</div>
      </div>
    `);
  });
  return blocks.join('');
}

function timelineHoursHtml(hourHeight, startHour = 7, endHour = 21) {
  const lines = [];
  for (let hour = startHour; hour <= endHour; hour += 1) {
    const top = (hour - startHour) * hourHeight;
    lines.push(`
      <div class="time-hour" style="top:${top}px">
        ${hour < endHour ? `<span class="time-hour-label">${pad2(hour)}:00</span>` : ''}
      </div>
    `);
  }
  return lines.join('');
}

function selectionTrayHtml() {
  const selection = state.selection;
  if (!selection) return '';
  const duration = selection.end - selection.start;
  const date = parseKey(selection.dateKey);
  return `
    <div class="selection-tray" role="status">
      <div class="selection-info">
        <span class="selection-range">${date.getMonth() + 1}月${date.getDate()}日 ${dayName(date)} · ${minutesToLabel(selection.start)}–${minutesToLabel(selection.end)}</span>
        <span class="selection-duration">${formatShortDuration(duration * 60)}</span>
      </div>
      <div class="selection-actions">
        <button type="button" class="btn btn-ghost btn-sm" data-action="selection-clear">取消</button>
        <button type="button" class="btn btn-outline btn-sm" data-action="selection-plan">安排日程</button>
        <button type="button" class="btn btn-primary btn-sm" data-action="selection-record">记录时间</button>
      </div>
    </div>
  `;
}

function renderDayView() {
  const date = parseKey(state.calDate);
  const focus = focusSecondsForDate(state.calDate);
  const weekday = dayName(date);
  const subtitle = `${weekday} · 专注 ${formatShortDuration(focus)}`;
  const gridHeight = (DAY_END_MIN - DAY_START_MIN) / 60 * DAY_HOUR_PX;
  const hours = timelineHoursHtml(DAY_HOUR_PX);
  const blocks = timelineBlocksForDate(state.calDate, DAY_HOUR_PX);
  const nowTop = (MOCK_NOW_MINUTES - DAY_START_MIN) / 60 * DAY_HOUR_PX;
  const selection = state.selection && state.selection.dateKey === state.calDate
    ? `<div class="timeline-selection" style="top:${(state.selection.start - DAY_START_MIN) / 60 * DAY_HOUR_PX}px;height:${(state.selection.end - state.selection.start) / 60 * DAY_HOUR_PX}px"><span class="timeline-selection-label">${minutesToLabel(state.selection.start)}–${minutesToLabel(state.selection.end)}</span></div>`
    : '';
  const records = recordsForDate(state.calDate);
  const distribution = new Map();
  records.forEach((record) => {
    const current = distribution.get(record.activityKey) || { name: record.activity, color: record.color, seconds: 0 };
    current.seconds += record.seconds;
    distribution.set(record.activityKey, current);
  });
  const distributionRows = [...distribution.values()]
    .sort((left, right) => right.seconds - left.seconds)
    .slice(0, 4)
    .map((item) => `
      <div class="sidebar-row">
        <span class="sidebar-row-name"><span class="dot" style="color:${item.color}"></span>${escapeHtml(item.name)}</span>
        <span class="sidebar-row-time">${formatShortDuration(item.seconds)}</span>
      </div>
    `).join('');
  return `
    <div class="calendar-pad">
      ${calendarToolbar(`${date.getMonth() + 1}月${date.getDate()}日`, subtitle)}
      <div class="day-layout">
        <div class="day-timeline" id="dayTimeline">
          <div class="time-grid" id="timeGrid" style="--grid-h:${gridHeight}px">
            <div class="time-grid-bg">${hours}</div>
            ${blocks}
            ${state.calDate === TODAY_KEY ? `<div class="now-line" style="top:${nowTop}px"><span class="now-label">现在 ${minutesToLabel(MOCK_NOW_MINUTES)}</span></div>` : ''}
            <div class="timeline-ghost" id="timelineGhost" hidden>${minutesToLabel(9 * 60)}</div>
            ${selection}
          </div>
        </div>
        <aside class="day-sidebar" aria-label="当日概览">
          <div class="sidebar-block">
            <div class="sidebar-label">当日专注</div>
            <div class="sidebar-total"${state.calDate === TODAY_KEY ? ' data-live-today="short"' : ''}>${formatShortDuration(focus)}</div>
          </div>
          <div class="sidebar-block">
            <div class="sidebar-label">活动分布</div>
            ${distributionRows || '<div class="sidebar-note">这一天还没有记录。</div>'}
          </div>
          <div class="sidebar-note">在时间轴上点击或拖动，选择一段时间，即可记录或安排。</div>
        </aside>
        ${selectionTrayHtml()}
      </div>
    </div>
  `;
}

function weekDates() {
  const start = startOfWeek(parseKey(state.calDate));
  return Array.from({ length: 7 }, (_, index) => addDays(start, index));
}

function renderWeekView() {
  const days = weekDates();
  const first = days[0];
  const last = days[6];
  const range = first.getMonth() === last.getMonth()
    ? `${first.getMonth() + 1}月${first.getDate()}日 – ${last.getDate()}日`
    : first.getFullYear() === last.getFullYear()
      ? `${first.getMonth() + 1}月${first.getDate()}日 – ${last.getMonth() + 1}月${last.getDate()}日`
      : `${first.getFullYear()}年${first.getMonth() + 1}月${first.getDate()}日 – ${last.getFullYear()}年${last.getMonth() + 1}月${last.getDate()}日`;
  const gridHeight = (DAY_END_MIN - DAY_START_MIN) / 60 * WEEK_HOUR_PX;
  const hours = [];
  for (let hour = 7; hour <= 21; hour += 1) {
    hours.push(`<div class="time-hour" style="top:${(hour - 7) * WEEK_HOUR_PX}px">${hour < 21 ? `<span class="time-hour-label">${pad2(hour)}:00</span>` : ''}</div>`);
  }
  const columns = days.map((day, index) => {
    const key = dateKey(day);
    const selection = state.selection && state.selection.dateKey === key
      ? `<div class="timeline-selection" style="top:${(state.selection.start - DAY_START_MIN) / 60 * WEEK_HOUR_PX}px;height:${(state.selection.end - state.selection.start) / 60 * WEEK_HOUR_PX}px"></div>`
      : '';
    return `
      <div class="week-col${key === TODAY_KEY ? ' today' : ''}" data-week-col="${key}" style="--week-hour:${WEEK_HOUR_PX}px">
        ${timelineBlocksForDate(key, WEEK_HOUR_PX, true)}
        ${selection}
      </div>
    `;
  }).join('');
  const nowTop = (MOCK_NOW_MINUTES - DAY_START_MIN) / 60 * WEEK_HOUR_PX;
  return `
    <div class="calendar-pad">
      ${calendarToolbar(`${first.getFullYear()}年${first.getMonth() + 1}月`, range)}
      <div class="week-layout">
        <div class="week-head">
          <div class="week-head-spacer"></div>
          ${days.map((day) => {
            const key = dateKey(day);
            return `
              <button type="button" class="week-day-head${key === TODAY_KEY ? ' today' : ''}" data-week-day="${key}" title="打开 ${day.getMonth() + 1}月${day.getDate()}日 时间轴">
                <span>${dayName(day)}</span>
                <strong>${day.getDate()}</strong>
              </button>
            `;
          }).join('')}
        </div>
        <div class="week-scroll">
          <div class="week-grid" id="weekGrid" style="--grid-h:${gridHeight}px;--week-hour:${WEEK_HOUR_PX}px">
            <div class="week-hours">${hours.join('')}</div>
            ${columns}
            ${days.some((day) => dateKey(day) === TODAY_KEY) ? `<div class="now-line" style="left:46px;top:${nowTop}px"><span class="now-label">现在 ${minutesToLabel(MOCK_NOW_MINUTES)}</span></div>` : ''}
          </div>
        </div>
        ${selectionTrayHtml()}
      </div>
    </div>
  `;
}

function monthHeatLevel(seconds) {
  if (seconds <= 0) return 0;
  if (seconds < 1800) return 1;
  if (seconds < 3600) return 2;
  if (seconds < 7200) return 3;
  return 4;
}

function renderYearView() {
  const year = parseKey(state.calDate).getFullYear();
  const months = [];
  let total = 0;
  for (let month = 0; month < 12; month += 1) {
    const first = new Date(year, month, 1);
    const last = new Date(year, month + 1, 0);
    let monthTotal = 0;
    const days = [];
    const leading = (first.getDay() + 6) % 7;
    for (let blank = 0; blank < leading; blank += 1) {
      days.push('<span class="year-day outside"><span></span></span>');
    }
    for (let day = 1; day <= last.getDate(); day += 1) {
      const date = new Date(year, month, day);
      const key = dateKey(date);
      const seconds = focusSecondsForDate(key);
      monthTotal += seconds;
      total += seconds;
      const level = monthHeatLevel(seconds);
      const future = date > TODAY;
      days.push(`
        <button type="button" class="year-day level-${level}${key === TODAY_KEY ? ' today' : ''}${future ? ' future' : ''}" data-year-day="${key}" title="${escapeHtml(`${month + 1}月${day}日${seconds ? ` · ${formatShortDuration(seconds)}` : ''}`)}">
          <span>${day}</span>
        </button>
      `);
    }
    while (days.length % 7 !== 0) {
      days.push('<span class="year-day outside"><span></span></span>');
    }
    months.push(`
      <div class="year-month">
        <div class="year-month-head">
          <button type="button" class="year-month-title" data-year-month="${month + 1}">${month + 1}月</button>
          <span class="year-month-total">${monthTotal > 0 ? formatShortDuration(monthTotal) : ''}</span>
        </div>
        <div class="year-weekdays" aria-hidden="true"><span>一</span><span>二</span><span>三</span><span>四</span><span>五</span><span>六</span><span>日</span></div>
        <div class="year-days">${days.join('')}</div>
      </div>
    `);
  }
  return `
    <div class="calendar-pad">
      ${calendarToolbar(`${year}年`, total > 0 ? `专注 ${formatShortDuration(total)}` : '')}
      <div class="year-grid">
        ${months.join('')}
      </div>
    </div>
  `;
}

function drawerEntriesHtml(key, records, plans) {
  const recordHtml = records
    .sort((left, right) => right.start - left.start)
    .map((record) => {
      const status = record.running ? '计时中' : record.paused ? '已暂停' : record.finished ? '记录' : '记录';
      return `
        <div class="drawer-entry${record.running ? ' running' : ''}">
          <div class="drawer-entry-time">${formatRecordRange(record).split('–').join('<br>')}</div>
          <div class="drawer-entry-mark" style="background:${record.color}"></div>
          <div class="drawer-entry-body">
            <div class="drawer-entry-title">${escapeHtml(record.title)}</div>
            <div class="drawer-entry-meta">${escapeHtml(record.activity)} · ${formatShortDuration(record.seconds)}</div>
          </div>
          <div class="drawer-entry-status">${status}</div>
        </div>
      `;
    }).join('');
  const planHtml = plans
    .sort((left, right) => left.start - right.start)
    .map((plan) => `
      <div class="drawer-entry">
        <div class="drawer-entry-time">${minutesToLabel(plan.start)}<br>${minutesToLabel(plan.start + plan.seconds / 60)}</div>
        <div class="drawer-entry-mark" style="background:${plan.color}"></div>
        <div class="drawer-entry-body">
          <div class="drawer-entry-title">${escapeHtml(plan.title)}</div>
          <div class="drawer-entry-meta">${escapeHtml(plan.activity)} · ${formatShortDuration(plan.seconds)}</div>
        </div>
        <div class="drawer-entry-status">${plan.status}</div>
      </div>
    `).join('');
  return `
    <section class="drawer-section">
      <div class="drawer-section-title">实际记录</div>
      ${recordHtml || '<div class="sidebar-note">这一天还没有实际记录。</div>'}
    </section>
    <section class="drawer-section">
      <div class="drawer-section-title">日程安排</div>
      ${planHtml || '<div class="sidebar-note">这一天还没有安排。</div>'}
    </section>
  `;
}

function renderDayDrawer() {
  const key = state.calDate;
  const date = parseKey(key);
  const records = recordsForDate(key);
  const plans = plansForDate(key);
  const focus = focusSecondsForDate(key);
  return `
    <aside class="day-drawer" aria-label="${date.getMonth() + 1}月${date.getDate()}日 详情">
      <div class="drawer-head">
        <div>
          <div class="drawer-date">${date.getMonth() + 1}月${date.getDate()}日</div>
          <div class="drawer-weekday">${date.getFullYear()}年 · ${dayName(date)}</div>
        </div>
        <button type="button" class="icon-btn sm" data-action="close-drawer" aria-label="关闭详情">${icon('x')}</button>
      </div>
      <div class="drawer-total">
        <div class="drawer-total-value"${key === TODAY_KEY ? ' data-live-today="short"' : ''}>${formatShortDuration(focus)}</div>
        <div class="drawer-total-label">当日专注</div>
      </div>
      <div class="drawer-scroll">
        ${drawerEntriesHtml(key, records, plans)}
        <button type="button" class="drawer-link" data-action="open-day">${icon('arrow-right', 'icon-sm')} 查看当日时间轴</button>
      </div>
      <div class="drawer-actions">
        <button type="button" class="btn btn-outline btn-sm" data-action="drawer-plan">${icon('calendar', 'icon-sm')} 安排日程</button>
        <button type="button" class="btn btn-primary btn-sm" data-action="drawer-record">${icon('plus', 'icon-sm')} 记录时间</button>
      </div>
    </aside>
  `;
}

function statusLabelForTask(task) {
  if (task.status === 'running') return `计时中 · ${formatCompactClock(task.elapsed)}`;
  if (task.status === 'paused') return `已暂停 · ${formatCompactClock(task.elapsed)}`;
  return task.totalSeconds > 0 ? `累计 ${formatShortDuration(task.totalSeconds)}` : '未开始';
}

function taskRowsHtml() {
  return tasks.map((task) => {
    const activity = ACTIVITIES[task.activityKey];
    const selected = task.id === state.selectedTaskId;
    const statusLabel = statusLabelForTask(task);
    return `
      <button type="button" class="task-row${selected ? ' selected' : ''}${task.status === 'running' ? ' running' : ''}" data-task-id="${task.id}" title="${escapeHtml(`${task.title} · ${statusLabel}`)}">
        <span class="task-row-text">
          <span class="task-row-title">${escapeHtml(task.title)}</span>
          <span class="task-row-status" data-task-status="${task.id}">
            <span class="activity-dot" style="background:${activity.color}"></span>
            <span class="task-row-status-text">${escapeHtml(`${activity.name} · ${statusLabel}`)}</span>
          </span>
        </span>
      </button>
    `;
  }).join('');
}

function renderTaskDrawer() {
  return `
    <aside class="task-drawer" aria-label="任务列表">
      <div class="drawer-head">
        <div>
          <div class="drawer-date">任务</div>
          <div class="drawer-weekday">${tasks.length} 个未完成任务</div>
        </div>
        <button type="button" class="icon-btn sm" data-action="close-drawer" aria-label="关闭任务列表">${icon('x')}</button>
      </div>
      <div class="task-drawer-list">
        ${taskRowsHtml() || '<div class="task-empty">还没有任务。点击顶栏的“新建”开始。</div>'}
      </div>
    </aside>
  `;
}
