let nextTaskId = 1;
let nextPlanId = 1;
let nextRecordId = 1;
let nextNoteId = 1;

function defaultDraftFor(tab) {
  return defaultDraft(tab);
}

function resetDraft(tab) {
  state.createDrafts[tab] = defaultDraft(tab);
  state.createDirty[tab] = false;
}

function setCreateError(message) {
  state.createError = message;
  const slot = document.getElementById('createError');
  if (slot) slot.textContent = message;
}

function setBodyPage(page) {
  state.page = page;
}

function navigateTo(page) {
  if (state.modal) closeModal({ discard: false });
  state.page = page;
  state.taskDrawer = false;
  state.dayDrawer = false;
  state.selection = null;
  state.calTimelineScroll = null;
  if (page === 'settings') {
    state.tagEditor = null;
  }
  renderNow();
}

function openCreate(tab = 'task', seed = null) {
  if (state.modal) return;
  state.createTab = ['task', 'plan', 'record', 'note'].includes(tab) ? tab : 'task';
  state.modal = { tab: state.createTab };
  state.createError = '';
  state.dayDrawer = false;
  state.taskDrawer = false;
  if (seed) applyCreateSeed(state.createTab, seed);
  renderNow();
}

function applyCreateSeed(tab, seed) {
  const draft = state.createDrafts[tab];
  if (!draft) return;
  if (state.createDirty[tab]) return;
  if (seed.date && Object.prototype.hasOwnProperty.call(draft, 'date')) {
    draft.date = seed.date;
  }
  if ((tab === 'record' || tab === 'plan') && seed.startMin != null) {
    draft.start = minutesToLabel(seed.startMin);
  }
  if ((tab === 'record' || tab === 'plan') && seed.endMin != null) {
    draft.end = minutesToLabel(seed.endMin);
  }
  if (tab === 'task' && seed.activityKey) {
    draft.activityKey = seed.activityKey;
  }
}

function closeModal({ discard = false } = {}) {
  if (!state.modal) return;
  if (discard) resetDraft(state.createTab);
  state.modal = null;
  state.createError = '';
  renderNow();
}

function clearSelection() {
  const scroller = document.querySelector('.day-timeline') || document.querySelector('.week-scroll');
  if (scroller) state.calTimelineScroll = scroller.scrollTop;
  state.selection = null;
  renderCalendarPage();
}

function applyRecordSearch() {
  const query = state.recordSearch.trim().toLowerCase();
  const rows = Array.from(document.querySelectorAll('#recordRows .record-row'));
  let visible = 0;
  rows.forEach((row) => {
    const matches = !query || (row.dataset.search || '').includes(query);
    row.hidden = !matches;
    if (matches) visible += 1;
  });
  const count = document.getElementById('recordListCount');
  if (count) count.textContent = query ? `匹配 ${visible} 条计时记录` : `${rows.length} 条计时记录`;
  const noMatch = document.getElementById('recordNoMatch');
  if (noMatch) noMatch.hidden = !(query && rows.length > 0 && visible === 0);
}

function pauseRunningExcept(taskId) {
  tasks.forEach((task) => {
    if (task.id !== taskId && task.status === 'running') task.status = 'paused';
  });
}

function ensureTaskTitle(task) {
  if (!String(task.title || '').trim()) {
    task.title = activityTag(task.activityKey).name;
  }
}

function startTask(task, { fresh = false } = {}) {
  if (!task) return;
  ensureTaskTitle(task);
  pauseRunningExcept(task.id);
  if (fresh || task.status === 'pending') {
    task.elapsed = 0;
    task.sessionStart = MOCK_NOW_MINUTES;
  } else if (task.sessionStart == null) {
    task.sessionStart = MOCK_NOW_MINUTES;
  }
  task.status = 'running';
  state.receipt = null;
  state.selectedTaskId = task.id;
  state.page = 'focus';
  state.taskDrawer = false;
  state.dayDrawer = false;
  state.receipt = null;
  renderNow();
}

function pauseTask(task) {
  if (!task || task.status !== 'running') return;
  task.status = 'paused';
  renderNow();
}

function resumeTask(task) {
  if (!task || task.status !== 'paused') return;
  pauseRunningExcept(task.id);
  task.status = 'running';
  state.selectedTaskId = task.id;
  state.receipt = null;
  renderNow();
}

function appendTaskRecord(task, seconds) {
  if (seconds <= 0) return;
  baseRecordsToday.push({
    id: `saved-${task.id}-${Date.now()}`,
    taskId: task.id,
    title: task.title,
    activityKey: task.activityKey,
    activity: activityTag(task.activityKey).name,
    color: activityTag(task.activityKey).color,
    className: activityTag(task.activityKey).className,
    start: task.sessionStart ?? MOCK_NOW_MINUTES,
    seconds: Math.round(seconds),
    finished: true
  });
}

function endTask(task) {
  if (!task || (task.status !== 'running' && task.status !== 'paused')) return;
  const seconds = Math.round(task.elapsed);
  appendTaskRecord(task, seconds);
  task.totalSeconds += seconds;
  task.status = 'pending';
  task.elapsed = 0;
  task.sessionStart = null;
  state.receipt = {
    taskId: task.id,
    title: task.title,
    activityKey: task.activityKey,
    seconds,
    mode: task.mode,
    targetMinutes: task.targetMinutes
  };
  state.selectedTaskId = task.id;
  state.page = 'focus';
  state.dayDrawer = false;
  state.taskDrawer = false;
  renderNow();
}

function updateFocusLive() {
  const focus = focusSecondsForDate(TODAY_KEY);
  const goal = focusGoalSeconds();
  const percent = Math.round(focus / goal * 100);
  const percentEl = document.getElementById('focusTodayPercent');
  const valueEl = document.getElementById('focusTodayValue');
  const barEl = document.getElementById('focusTodayBar');
  if (percentEl) percentEl.textContent = `${percent}%`;
  if (valueEl) valueEl.textContent = formatShortDuration(focus);
  if (barEl) barEl.style.width = `${clamp(percent, 0, 100)}%`;

  const selected = selectedTask();
  if (!state.receipt && selected && (selected.status === 'running' || selected.status === 'paused')) {
    const timerEl = document.getElementById('focusBigTimer');
    const subEl = document.getElementById('focusTimerSub');
    if (timerEl) timerEl.textContent = formatLongClock(taskDisplaySeconds(selected));
    if (subEl) subEl.textContent = focusTimerSubText(selected);
    if (selected.status === 'running' && selected.mode === 'countdown' && selected.targetMinutes) {
      const progress = document.querySelector('.focus-operation .timer-progress > span');
      if (progress) {
        progress.style.width = `${clamp(selected.elapsed / (selected.targetMinutes * 60) * 100, 0, 100)}%`;
      }
    }
  }
}

function updateLive() {
  renderHeader();
  const focus = focusSecondsForDate(TODAY_KEY);
  document.querySelectorAll('[data-live-today]').forEach((element) => {
    element.textContent = element.dataset.liveToday === 'long'
      ? formatLongClock(focus)
      : formatShortDuration(focus);
  });
  document.querySelectorAll('[data-live-record]').forEach((element) => {
    const task = tasks.find((item) => item.id === element.dataset.liveRecord);
    if (task) element.textContent = formatShortDuration(task.elapsed);
  });
  tasks.forEach((task) => {
    const text = document.querySelector(`[data-task-status="${task.id}"] .task-row-status-text`);
    if (text) {
      text.textContent = `${activityTag(task.activityKey).name} · ${statusLabelForTask(task)}`;
    }
  });
  if (state.page === 'focus') updateFocusLive();
}

function tick() {
  if (state.frozen) return;
  const running = tasks.find((task) => task.status === 'running');
  if (running) {
    running.elapsed += 1;
    if (running.mode === 'countdown' && running.targetMinutes
      && running.elapsed >= running.targetMinutes * 60) {
      endTask(running);
      return;
    }
  }
  updateLive();
}

function newTaskFromDraft(draft, startImmediately) {
  if (!draft.activityKey || !settingsTags.some((tag) => tag.id === draft.activityKey)) {
    setCreateError('先选择一个活动。');
    return;
  }
  const activity = activityTag(draft.activityKey);
  if (draft.mode === 'countdown') {
    const minutes = Number.parseInt(String(draft.minutes), 10);
    if (!Number.isInteger(minutes) || minutes < 1 || minutes > 1440 || String(draft.minutes).trim() !== String(minutes)) {
      setCreateError('请输入 1–1440 之间的整数分钟数。');
      return;
    }
  }
  const title = String(draft.description || '').trim() || activity.name;
  const task = {
    id: `task-${nextTaskId++}`,
    title,
    activityKey: draft.activityKey,
    status: startImmediately ? 'running' : 'pending',
    elapsed: 0,
    totalSeconds: 0,
    sessionStart: startImmediately ? MOCK_NOW_MINUTES : null,
    mode: draft.mode,
    targetMinutes: draft.mode === 'countdown' ? Number.parseInt(String(draft.minutes), 10) : null
  };
  if (startImmediately) pauseRunningExcept(task.id);
  tasks.unshift(task);
  state.selectedTaskId = task.id;
  state.receipt = null;
  state.page = 'focus';
  state.modal = null;
  state.createError = '';
  state.taskDrawer = false;
  state.dayDrawer = false;
  state.selection = null;
  state.calTimelineScroll = null;
  resetDraft('task');
  renderNow();
}

function validateDateValue(value) {
  return /^\d{4}-\d{2}-\d{2}$/.test(String(value)) && !Number.isNaN(parseKey(value).getTime());
}

function timeRangeFromDraft(draft) {
  const start = timeToMinutes(draft.start);
  const end = timeToMinutes(draft.end);
  if (start == null) return { error: '请填写开始时间。' };
  if (end == null) return { error: '请填写结束时间。' };
  if (end <= start) return { error: '结束时间要晚于开始时间。' };
  return { start, end };
}

function savePlanFromDraft(draft) {
  const title = String(draft.title || '').trim();
  if (!title) return setCreateError('请填写标题。');
  if (!draft.activityKey || !settingsTags.some((tag) => tag.id === draft.activityKey)) {
    return setCreateError('请选择一个活动。');
  }
  if (!validateDateValue(draft.date)) return setCreateError('请选择日期。');
  const range = timeRangeFromDraft(draft);
  if (range.error) return setCreateError(range.error);
  const activity = activityTag(draft.activityKey);
  const list = extraPlans[draft.date] || (extraPlans[draft.date] = []);
  list.push({
    id: `manual-plan-${nextPlanId++}`,
    title,
    activityKey: draft.activityKey,
    activity: activity.name,
    color: activity.color,
    className: activity.className,
    status: '待办',
    start: range.start,
    seconds: (range.end - range.start) * 60
  });
  finishCreate('plan', '安排已保存。');
  revealSavedDateInCalendar(draft.date);
  renderNow();
  showToast('安排已保存。');
}

function saveRecordFromDraft(draft) {
  const wasRecords = state.page === 'records';
  if (!draft.activityKey || !settingsTags.some((tag) => tag.id === draft.activityKey)) {
    return setCreateError('请选择一个活动。');
  }
  if (!validateDateValue(draft.date)) return setCreateError('请选择日期。');
  if (draft.date > TODAY_KEY) return setCreateError('补记不能晚于今天。');
  const range = timeRangeFromDraft(draft);
  if (range.error) return setCreateError(range.error);
  const activity = activityTag(draft.activityKey);
  const title = String(draft.description || '').trim() || activity.name;
  const list = extraRecords[draft.date] || (extraRecords[draft.date] = []);
  list.push({
    id: `manual-record-${nextRecordId++}`,
    title,
    activityKey: draft.activityKey,
    activity: activity.name,
    color: activity.color,
    className: activity.className,
    start: range.start,
    seconds: (range.end - range.start) * 60,
    finished: true
  });
  finishCreate('record', '记录已保存。');
  if (wasRecords) {
    state.page = 'records';
    state.recordDate = draft.date;
    state.recordSearch = '';
    state.expandedRecord = null;
    state.dayDrawer = false;
  } else {
    revealSavedDateInCalendar(draft.date);
  }
  renderNow();
  showToast('记录已保存。');
}

function saveNoteFromDraft(draft) {
  if (!validateDateValue(draft.date)) return setCreateError('请选择日期。');
  const time = timeToMinutes(draft.time);
  if (time == null) return setCreateError('请填写时间。');
  const text = String(draft.text || '').trim();
  if (!text) return setCreateError('写下一点内容后再保存。');
  const list = extraNotes[draft.date] || (extraNotes[draft.date] = []);
  list.push({ time: minutesToLabel(time), text });
  finishCreate('note', '随手记已保存。');
  state.page = 'records';
  state.recordDate = draft.date;
  state.recordSearch = '';
  state.expandedRecord = null;
  state.dayDrawer = false;
  state.taskDrawer = false;
  renderNow();
  showToast('随手记已保存。');
}

function finishCreate(tab, message) {
  state.modal = null;
  state.createError = '';
  resetDraft(tab);
  state.dayDrawer = false;
  state.taskDrawer = false;
  if (state.selection) state.selection = null;
  state.calTimelineScroll = null;
}

function revealSavedDateInCalendar(dateKey) {
  const wasCalendar = state.page === 'calendar';
  state.page = 'calendar';
  state.calDate = dateKey;
  state.taskDrawer = false;
  state.selection = null;
  state.calTimelineScroll = null;
  if (!wasCalendar) {
    state.calView = 'month';
    state.dayDrawer = true;
  } else if (state.calView === 'month') {
    state.dayDrawer = true;
  } else {
    state.dayDrawer = false;
  }
}

function openCreationFromSelection(tab) {
  const selection = state.selection;
  if (!selection) return;
  openCreate(tab, {
    date: selection.dateKey,
    startMin: selection.start,
    endMin: selection.end
  });
}

function clearCreateDraft(tab) {
  resetDraft(tab);
}

function handleCreateField(name, value) {
  const tab = state.createTab;
  const draft = state.createDrafts[tab];
  if (!draft || !Object.prototype.hasOwnProperty.call(draft, name)) return;
  draft[name] = value;
  state.createDirty[tab] = true;
  state.createError = '';
  const slot = document.getElementById('createError');
  if (slot) slot.textContent = '';
}

function handleSetupField(name, value) {
  const task = selectedTask();
  if (!task) return;
  if (name === 'activityKey') {
    if (!settingsTags.some((tag) => tag.id === value)) return;
    task.activityKey = value;
  } else if (name === 'description') {
    task.title = value;
  } else if (name === 'minutes') {
    const minutes = Number.parseInt(value, 10);
    if (Number.isInteger(minutes) && minutes > 0) task.targetMinutes = minutes;
  }
}

function saveTagEditor() {
  const editor = state.tagEditor;
  if (!editor) return;
  const name = String(editor.name || '').trim();
  if (!name) {
    showToast('请输入活动名称。');
    return;
  }
  if (settingsTags.some((tag) => tag.id !== editor.id && tag.name === name)) {
    showToast('已经有同名活动。');
    return;
  }
  if (editor.id) {
    const tag = settingsTags.find((item) => item.id === editor.id);
    if (tag) {
      tag.name = name;
      tag.className = editor.className;
      tag.color = editor.color;
      if (ACTIVITIES[tag.id]) {
        ACTIVITIES[tag.id] = { name, color: tag.color, className: tag.className };
      }
    }
  } else {
    const id = `custom-${nextTagId++}`;
    settingsTags.push({ id, name, className: editor.className, color: editor.color });
    ACTIVITIES[id] = { name, color: editor.color, className: editor.className };
  }
  state.tagEditor = null;
  state.settingsTagForm = false;
  renderNow();
  showToast('活动已保存。');
}

function startTypingSession() {
  state.frozen = state.frozen;
}

function bindTimelineDrag() {
  setupTimelineInteractions();
}

function setupTimelineInteractions() {
  const dayGrid = document.getElementById('timeGrid');
  if (dayGrid) {
    const ghost = document.getElementById('timelineGhost');
    const timeline = document.getElementById('dayTimeline');
    let drag = null;
    const pointToMinute = (clientY) => {
      const rect = dayGrid.getBoundingClientRect();
      const raw = DAY_START_MIN + (clientY - rect.top) / DAY_HOUR_PX * 60;
      return clamp(raw, DAY_START_MIN, DAY_END_MIN);
    };
    const snap = (minute) => Math.round((minute - DAY_START_MIN) / GRID_STEP) * GRID_STEP + DAY_START_MIN;
    const updateGhost = (clientY) => {
      if (!ghost) return;
      const start = clamp(snap(pointToMinute(clientY)), DAY_START_MIN, DAY_END_MIN - 30);
      ghost.hidden = false;
      ghost.style.top = `${(start - DAY_START_MIN) / 60 * DAY_HOUR_PX}px`;
      ghost.style.height = `${30 / 60 * DAY_HOUR_PX}px`;
      ghost.textContent = `${minutesToLabel(start)}–${minutesToLabel(start + 30)}`;
    };
    dayGrid.addEventListener('pointermove', (event) => {
      if (drag) return;
      updateGhost(event.clientY);
    });
    dayGrid.addEventListener('pointerleave', () => {
      if (!drag && ghost) ghost.hidden = true;
    });
    dayGrid.addEventListener('pointerdown', (event) => {
      if (event.button !== 0) return;
      event.preventDefault();
      const anchor = clamp(snap(pointToMinute(event.clientY)), DAY_START_MIN, DAY_END_MIN - GRID_STEP);
      const preview = document.createElement('div');
      preview.className = 'timeline-selection';
      const label = document.createElement('span');
      label.className = 'timeline-selection-label';
      preview.appendChild(label);
      dayGrid.appendChild(preview);
      if (ghost) ghost.hidden = true;
      drag = { anchor };
      const draw = (clientY) => {
        const current = clamp(snap(pointToMinute(clientY)), DAY_START_MIN, DAY_END_MIN);
        let start;
        let end;
        if (current === drag.anchor) {
          start = drag.anchor;
          end = Math.min(drag.anchor + 30, DAY_END_MIN);
        } else {
          start = Math.min(drag.anchor, current);
          end = Math.max(drag.anchor, current);
        }
        preview.style.top = `${(start - DAY_START_MIN) / 60 * DAY_HOUR_PX}px`;
        preview.style.height = `${(end - start) / 60 * DAY_HOUR_PX}px`;
        label.textContent = `${minutesToLabel(start)}–${minutesToLabel(end)}`;
        drag.current = { start, end };
      };
      draw(event.clientY);
      const move = (moveEvent) => {
        if (!drag) return;
        draw(moveEvent.clientY);
      };
      const up = () => {
        if (!drag) return;
        const { start, end } = drag.current || {
          start: drag.anchor,
          end: Math.min(drag.anchor + 30, DAY_END_MIN)
        };
        window.removeEventListener('pointermove', move);
        window.removeEventListener('pointerup', up);
        drag = null;
        state.selection = { dateKey: state.calDate, start, end };
        state.calTimelineScroll = timeline ? timeline.scrollTop : null;
        renderCalendarPage();
      };
      window.addEventListener('pointermove', move);
      window.addEventListener('pointerup', up);
    });
  }

  const weekGrid = document.getElementById('weekGrid');
  if (weekGrid) {
    const scroller = weekGrid.closest('.week-scroll');
    let drag = null;
    const pointToMinute = (clientY) => {
      const rect = weekGrid.getBoundingClientRect();
      const raw = DAY_START_MIN + (clientY - rect.top) / WEEK_HOUR_PX * 60;
      return clamp(raw, DAY_START_MIN, DAY_END_MIN);
    };
    const snap = (minute) => Math.round((minute - DAY_START_MIN) / GRID_STEP) * GRID_STEP + DAY_START_MIN;
    weekGrid.addEventListener('pointerdown', (event) => {
      if (event.button !== 0) return;
      const column = event.target.closest('.week-col');
      if (!column) return;
      event.preventDefault();
      const dateKeyValue = column.dataset.weekCol;
      const anchor = clamp(snap(pointToMinute(event.clientY)), DAY_START_MIN, DAY_END_MIN - GRID_STEP);
      const preview = document.createElement('div');
      preview.className = 'timeline-selection';
      column.appendChild(preview);
      drag = { anchor, dateKey: dateKeyValue };
      const draw = (clientY) => {
        const current = clamp(snap(pointToMinute(clientY)), DAY_START_MIN, DAY_END_MIN);
        let start;
        let end;
        if (current === drag.anchor) {
          start = drag.anchor;
          end = Math.min(drag.anchor + 30, DAY_END_MIN);
        } else {
          start = Math.min(drag.anchor, current);
          end = Math.max(drag.anchor, current);
        }
        preview.style.top = `${(start - DAY_START_MIN) / 60 * WEEK_HOUR_PX}px`;
        preview.style.height = `${(end - start) / 60 * WEEK_HOUR_PX}px`;
        drag.current = { start, end };
      };
      draw(event.clientY);
      const move = (moveEvent) => {
        if (!drag) return;
        draw(moveEvent.clientY);
      };
      const up = () => {
        if (!drag) return;
        const { start, end } = drag.current || {
          start: drag.anchor,
          end: Math.min(drag.anchor + 30, DAY_END_MIN)
        };
        const dateKeyValue = drag.dateKey;
        window.removeEventListener('pointermove', move);
        window.removeEventListener('pointerup', up);
        drag = null;
        state.calDate = dateKeyValue;
        state.selection = { dateKey: dateKeyValue, start, end };
        state.calTimelineScroll = scroller ? scroller.scrollTop : null;
        renderCalendarPage();
      };
      window.addEventListener('pointermove', move);
      window.addEventListener('pointerup', up);
    });
  }
}

function handleClick(event) {
  const target = event.target;
  if (!(target instanceof Element)) return;

  if (target.classList.contains('modal-overlay')) {
    closeModal({ discard: false });
    return;
  }

  const nav = target.closest('[data-nav]');
  if (nav) {
    navigateTo(nav.dataset.nav);
    return;
  }
  if (target.closest('#newButton')) {
    if (!state.modal) {
      openCreate('task');
    }
    return;
  }
  if (target.closest('#settingsButton')) {
    navigateTo('settings');
    return;
  }
  if (target.closest('#tasksButton')) {
    if (state.modal) closeModal({ discard: false });
    state.taskDrawer = !state.taskDrawer;
    state.dayDrawer = false;
    renderNow();
    return;
  }
  if (target.closest('#timerChipOpen')) {
    const task = chipTask();
    if (!task) return;
    if (state.modal) closeModal({ discard: false });
    state.selectedTaskId = task.id;
    state.page = 'focus';
    state.dayDrawer = false;
    state.taskDrawer = false;
    state.receipt = null;
    state.selection = null;
    state.calTimelineScroll = null;
    renderNow();
    return;
  }
  if (target.closest('#timerChipPause')) {
    const task = chipTask();
    if (!task) return;
    if (task.status === 'running') pauseTask(task);
    else if (task.status === 'paused') resumeTask(task);
    return;
  }

  const scale = target.closest('[data-cal-scale]');
  if (scale) {
    state.calView = scale.dataset.calScale;
    state.selection = null;
    state.dayDrawer = false;
    state.taskDrawer = false;
    state.calTimelineScroll = null;
    renderNow();
    return;
  }
  const calNav = target.closest('[data-cal-nav]');
  if (calNav) {
    const direction = Number(calNav.dataset.calNav);
    const current = parseKey(state.calDate);
    let next = current;
    if (state.calView === 'month') next = addMonths(current, direction);
    if (state.calView === 'week') next = addDays(current, direction * 7);
    if (state.calView === 'day') next = addDays(current, direction);
    if (state.calView === 'year') next = addMonths(current, direction * 12);
    state.calDate = dateKey(next);
    state.selection = null;
    state.dayDrawer = false;
    state.calTimelineScroll = null;
    renderNow();
    return;
  }
  const dayCell = target.closest('[data-day-cell]');
  if (dayCell) {
    state.calDate = dayCell.dataset.dayCell;
    state.dayDrawer = true;
    state.taskDrawer = false;
    state.selection = null;
    renderNow();
    return;
  }
  const weekDay = target.closest('[data-week-day]');
  if (weekDay) {
    state.calDate = weekDay.dataset.weekDay;
    state.calView = 'day';
    state.selection = null;
    state.dayDrawer = false;
    state.calTimelineScroll = null;
    renderNow();
    return;
  }
  const yearDay = target.closest('[data-year-day]');
  if (yearDay) {
    state.calDate = yearDay.dataset.yearDay;
    state.calView = 'day';
    state.selection = null;
    state.dayDrawer = false;
    state.calTimelineScroll = null;
    renderNow();
    return;
  }
  const yearMonth = target.closest('[data-year-month]');
  if (yearMonth) {
    const year = parseKey(state.calDate).getFullYear();
    state.calDate = dateKey(new Date(year, Number(yearMonth.dataset.yearMonth) - 1, 1));
    state.calView = 'month';
    state.selection = null;
    state.dayDrawer = false;
    renderNow();
    return;
  }
  const heatDate = target.closest('[data-heat-date]');
  if (heatDate) {
    state.recordDate = heatDate.dataset.heatDate;
    state.expandedRecord = null;
    state.recordSearch = '';
    renderNow();
    return;
  }
  const analysisPeriod = target.closest('[data-analysis-period]');
  if (analysisPeriod) {
    state.analysisPeriod = Number(analysisPeriod.dataset.analysisPeriod);
    state.expandedAnalysisDay = null;
    renderNow();
    return;
  }
  const analysisScope = target.closest('[data-analysis-scope]');
  if (analysisScope) {
    state.analysisScope = analysisScope.dataset.analysisScope;
    state.expandedAnalysisDay = null;
    renderNow();
    return;
  }
  const taskRow = target.closest('[data-task-id]');
  if (taskRow) {
    const fromDrawer = Boolean(taskRow.closest('.task-drawer'));
    state.selectedTaskId = taskRow.dataset.taskId;
    state.receipt = null;
    if (fromDrawer) {
      state.page = 'focus';
      state.taskDrawer = false;
    }
    state.dayDrawer = false;
    renderNow();
    return;
  }
  const setupMode = target.closest('[data-setup-mode]');
  if (setupMode) {
    const task = selectedTask();
    if (!task) return;
    task.mode = setupMode.dataset.setupMode;
    if (task.mode === 'countdown' && !task.targetMinutes) task.targetMinutes = 45;
    renderNow();
    return;
  }
  const setupMinutes = target.closest('[data-setup-minutes]');
  if (setupMinutes) {
    const task = selectedTask();
    if (!task) return;
    task.mode = 'countdown';
    task.targetMinutes = Number(setupMinutes.dataset.setupMinutes);
    renderNow();
    return;
  }
  const actionEl = target.closest('[data-action]');
  if (!actionEl) return;
  const action = actionEl.dataset.action;
  const selected = selectedTask();

  switch (action) {
    case 'calendar-today':
      state.calDate = TODAY_KEY;
      state.selection = null;
      state.dayDrawer = false;
      state.taskDrawer = false;
      state.calTimelineScroll = null;
      renderNow();
      break;
    case 'close-drawer':
      state.dayDrawer = false;
      state.taskDrawer = false;
      renderNow();
      break;
    case 'open-day':
      state.calView = 'day';
      state.dayDrawer = false;
      state.selection = null;
      state.calTimelineScroll = null;
      renderNow();
      break;
    case 'selection-clear':
      clearSelection();
      break;
    case 'selection-record':
      openCreationFromSelection('record');
      break;
    case 'selection-plan':
      openCreationFromSelection('plan');
      break;
    case 'drawer-record':
      openCreate('record', { date: state.calDate });
      break;
    case 'drawer-plan':
      openCreate('plan', { date: state.calDate });
      break;
    case 'record-prev': {
      const date = addDays(parseKey(state.recordDate), -1);
      state.recordDate = dateKey(date);
      state.expandedRecord = null;
      renderNow();
      break;
    }
    case 'record-next': {
      if (state.recordDate >= TODAY_KEY) break;
      const date = addDays(parseKey(state.recordDate), 1);
      state.recordDate = dateKey(date);
      state.expandedRecord = null;
      renderNow();
      break;
    }
    case 'record-today':
      state.recordDate = TODAY_KEY;
      state.expandedRecord = null;
      renderNow();
      break;
    case 'new-record':
      openCreate('record', { date: state.recordDate });
      break;
    case 'export-records':
      showToast('已准备导出。原型不会写入文件。');
      break;
    case 'clear-record-search':
      state.recordSearch = '';
      {
        const input = document.getElementById('recordSearch');
        if (input) {
          input.value = '';
          input.focus();
        }
      }
      applyRecordSearch();
      break;
    case 'toggle-record': {
      const row = actionEl.closest('.record-row');
      if (!row) break;
      const id = actionEl.dataset.record;
      const open = !row.classList.contains('open');
      row.classList.toggle('open', open);
      actionEl.setAttribute('aria-expanded', String(open));
      state.expandedRecord = open ? id : null;
      break;
    }
    case 'toggle-analysis-day': {
      const row = actionEl.closest('.analysis-row');
      if (!row) break;
      const id = actionEl.dataset.analysisDate;
      const open = !row.classList.contains('open');
      row.classList.toggle('open', open);
      actionEl.setAttribute('aria-expanded', String(open));
      state.expandedAnalysisDay = open ? id : null;
      break;
    }
    case 'analysis-open-day':
      state.page = 'records';
      state.recordDate = actionEl.dataset.analysisDate;
      state.recordSearch = '';
      state.expandedRecord = null;
      state.expandedAnalysisDay = null;
      state.dayDrawer = false;
      state.taskDrawer = false;
      renderNow();
      break;
    case 'setting-toggle': {
      const setting = actionEl.dataset.setting;
      if (setting === 'pinClock') state.pinClock = !state.pinClock;
      if (setting === 'completionSound') state.completionSound = !state.completionSound;
      renderNow();
      break;
    }
    case 'check-updates':
      showToast('已经是最新版本。');
      break;
    case 'open-data-folder':
      showToast('数据保存在这台设备上。原型不会打开 Finder。');
      break;
    case 'quit-app':
      showToast('原型不会退出应用。');
      break;
    case 'tag-new':
      state.tagEditor = { id: null, name: '', className: 'positive', color: CLASSES[0].color };
      state.settingsTagForm = true;
      renderNow();
      {
        const input = document.getElementById('tagName');
        if (input) input.focus();
      }
      break;
    case 'tag-edit': {
      const tag = settingsTags.find((item) => item.id === actionEl.dataset.tagId);
      if (!tag) break;
      state.tagEditor = { id: tag.id, name: tag.name, className: tag.className, color: tag.color };
      state.settingsTagForm = true;
      renderNow();
      break;
    }
    case 'tag-cancel':
      state.tagEditor = null;
      state.settingsTagForm = false;
      renderNow();
      break;
    case 'tag-save':
      saveTagEditor();
      break;
    case 'focus-toggle':
      if (selected && selected.status === 'running') pauseTask(selected);
      else if (selected && selected.status === 'paused') resumeTask(selected);
      break;
    case 'focus-end':
      if (selected) endTask(selected);
      break;
    case 'setup-save':
      if (selected) {
        ensureTaskTitle(selected);
        if (selected.mode === 'countdown') {
          const minutes = Number.parseInt(document.getElementById('setupMinutes')?.value || '', 10);
          if (!Number.isInteger(minutes) || minutes < 1 || minutes > 1440) {
            showToast('请输入 1–1440 之间的整数分钟数。');
            break;
          }
          selected.targetMinutes = minutes;
        }
        renderNow();
      }
      break;
    case 'setup-start':
      if (selected) {
        ensureTaskTitle(selected);
        if (selected.mode === 'countdown') {
          const minutes = Number.parseInt(document.getElementById('setupMinutes')?.value || '', 10);
          if (!Number.isInteger(minutes) || minutes < 1 || minutes > 1440) {
            showToast('请输入 1–1440 之间的整数分钟数。');
            break;
          }
          selected.targetMinutes = minutes;
        }
        startTask(selected);
      }
      break;
    case 'receipt-repeat': {
      const task = tasks.find((item) => item.id === state.receipt?.taskId);
      if (task) startTask(task, { fresh: true });
      break;
    }
    case 'receipt-view':
      state.page = 'records';
      state.recordDate = TODAY_KEY;
      state.recordSearch = '';
      state.expandedRecord = null;
      state.receipt = null;
      renderNow();
      break;
    case 'create-tab':
      state.createTab = actionEl.dataset.tab;
      state.createError = '';
      renderModal();
      break;
    case 'modal-close':
      closeModal({ discard: false });
      break;
    case 'modal-cancel':
      closeModal({ discard: true });
      break;
    case 'create-mode': {
      const draft = state.createDrafts.task;
      draft.mode = actionEl.dataset.mode || 'countup';
      state.createDirty.task = true;
      state.createError = '';
      renderModal();
      break;
    }
    case 'create-minutes': {
      const draft = state.createDrafts.task;
      draft.minutes = actionEl.dataset.minutes || '25';
      state.createDirty.task = true;
      state.createError = '';
      renderModal();
      break;
    }
    case 'create-save-task':
      newTaskFromDraft(state.createDrafts.task, false);
      break;
    case 'create-start-task':
      newTaskFromDraft(state.createDrafts.task, true);
      break;
    case 'create-save':
      if (state.createTab === 'plan') {
        savePlanFromDraft(state.createDrafts.plan);
      } else if (state.createTab === 'record') {
        saveRecordFromDraft(state.createDrafts.record);
      } else if (state.createTab === 'note') {
        saveNoteFromDraft(state.createDrafts.note);
      }
      break;
    default:
      break;
  }
}

function handleInput(event) {
  const target = event.target;
  if (!(target instanceof HTMLElement)) return;
  if (target.id === 'recordSearch') {
    state.recordSearch = target.value;
    applyRecordSearch();
    return;
  }
  if (target.dataset.createField) {
    handleCreateField(target.dataset.createField, target.value);
    return;
  }
  if (target.dataset.setupField) {
    handleSetupField(target.dataset.setupField, target.value);
    return;
  }
  if (target.dataset.tagField) {
    const field = target.dataset.tagField;
    if (!state.tagEditor) return;
    state.tagEditor[field] = target.value;
    if (field === 'color') {
      const value = document.getElementById('tagColorValue');
      if (value) value.textContent = target.value.toUpperCase();
    }
    return;
  }
  if (target.dataset.settingGoal !== undefined) {
    state.dailyGoal = target.value;
  }
}

function handleChange(event) {
  const target = event.target;
  if (!(target instanceof HTMLElement)) return;
  if (target.dataset.createField) {
    handleCreateField(target.dataset.createField, target.value);
  } else if (target.dataset.setupField) {
    if (target.dataset.setupField === 'minutes') {
      const task = selectedTask();
      if (task) {
        const minutes = Number.parseInt(target.value, 10);
        if (Number.isInteger(minutes) && minutes >= 1 && minutes <= 1440) {
          task.targetMinutes = minutes;
        }
      }
    } else {
      handleSetupField(target.dataset.setupField, target.value);
    }
  } else if (target.dataset.tagField) {
    const field = target.dataset.tagField;
    if (state.tagEditor) state.tagEditor[field] = target.value;
  } else if (target.dataset.settingGoal !== undefined) {
    const minutes = Number.parseInt(String(target.value).trim(), 10);
    if (Number.isInteger(minutes) && minutes >= 1 && minutes <= 1440) {
      state.dailyGoal = String(minutes);
      target.value = String(minutes);
    } else {
      target.value = state.dailyGoal;
      showToast('每日目标请填写 1–1440 之间的分钟数。');
    }
  }
}

function handleKeydown(event) {
  if (event.key === 'Escape') {
    if (state.modal) {
      event.preventDefault();
      closeModal({ discard: false });
      return;
    }
    if (state.tagEditor) {
      event.preventDefault();
      state.tagEditor = null;
      state.settingsTagForm = false;
      renderNow();
      return;
    }
    if (state.dayDrawer || state.taskDrawer) {
      event.preventDefault();
      state.dayDrawer = false;
      state.taskDrawer = false;
      renderNow();
      return;
    }
    if (state.selection) {
      event.preventDefault();
      clearSelection();
      return;
    }
    if (state.page === 'focus' || state.page === 'settings') {
      event.preventDefault();
      navigateTo('calendar');
      return;
    }
    return;
  }
  if (event.key === 'Tab' && state.modal) {
    const dialog = document.querySelector('.create-dialog');
    if (!dialog) return;
    const focusables = Array.from(dialog.querySelectorAll('button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])'))
      .filter((element) => element.offsetParent !== null);
    if (focusables.length === 0) return;
    const first = focusables[0];
    const last = focusables[focusables.length - 1];
    if (!dialog.contains(document.activeElement)) {
      event.preventDefault();
      first.focus();
    } else if (event.shiftKey && document.activeElement === first) {
      event.preventDefault();
      last.focus();
    } else if (!event.shiftKey && document.activeElement === last) {
      event.preventDefault();
      first.focus();
    }
  }
}

document.addEventListener('click', handleClick);
document.addEventListener('input', handleInput);
document.addEventListener('change', handleChange);
document.addEventListener('keydown', handleKeydown);

renderNow();
if (!state.frozen) {
  window.setInterval(tick, 1000);
}
