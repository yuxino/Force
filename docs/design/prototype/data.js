'use strict';

const params = new URLSearchParams(location.search);
const TODAY = new Date(2026, 11, 14);
const TODAY_KEY = '2026-12-14';
const MOCK_NOW_MINUTES = 14 * 60 + 18;
const DAY_START_MIN = 7 * 60;
const DAY_END_MIN = 21 * 60;
const DAY_HOUR_PX = 48;
const WEEK_HOUR_PX = 34;
const GRID_STEP = 15;
const clamp = (value, min, max) => Math.min(max, Math.max(min, value));
const pad2 = (value) => String(value).padStart(2, '0');
const escapeHtml = (value) => String(value ?? '').replace(/[&<>"']/g, (char) => ({
  '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;'
}[char]));
const icon = (name, extra = '') => `<svg class="icon ${extra}" aria-hidden="true"><use href="#i-${name}"></use></svg>`;

function dateKey(date) {
  return `${date.getFullYear()}-${pad2(date.getMonth() + 1)}-${pad2(date.getDate())}`;
}
function parseKey(key) {
  const [year, month, day] = String(key).split('-').map(Number);
  return new Date(year, month - 1, day);
}
function addDays(date, count) {
  const next = new Date(date.getFullYear(), date.getMonth(), date.getDate());
  next.setDate(next.getDate() + count);
  return next;
}
function addMonths(date, count) {
  const target = new Date(date.getFullYear(), date.getMonth() + count, 1);
  const last = new Date(target.getFullYear(), target.getMonth() + 1, 0).getDate();
  return new Date(target.getFullYear(), target.getMonth(), Math.min(date.getDate(), last));
}
function startOfWeek(date) {
  const next = new Date(date.getFullYear(), date.getMonth(), date.getDate());
  const weekday = (next.getDay() + 6) % 7;
  next.setDate(next.getDate() - weekday);
  return next;
}
function dayName(date) {
  return ['周日', '周一', '周二', '周三', '周四', '周五', '周六'][date.getDay()];
}
function isFutureKey(key) {
  return parseKey(key) > TODAY;
}
function isSameDay(key, date) {
  return key === dateKey(date);
}
function minutesToLabel(minutes) {
  const whole = Math.floor(clamp(minutes, 0, 24 * 60));
  return `${pad2(Math.floor(whole / 60))}:${pad2(whole % 60)}`;
}
function timeToMinutes(value) {
  const match = /^(\d{1,2}):(\d{2})$/.exec(String(value).trim());
  if (!match) return null;
  const hour = Number(match[1]);
  const minute = Number(match[2]);
  if (hour > 23 || minute > 59) return null;
  return hour * 60 + minute;
}
function formatShortDuration(seconds) {
  const value = Math.max(0, Math.floor(seconds));
  if (value < 60) return `${value} 秒`;
  if (value < 3600) return `${Math.floor(value / 60)} 分`;
  const hours = Math.floor(value / 3600);
  const minutes = Math.floor((value % 3600) / 60);
  return minutes === 0 ? `${hours} 小时` : `${hours} 小时 ${minutes} 分`;
}
function formatCompactClock(seconds) {
  const value = Math.max(0, Math.floor(seconds));
  const hours = Math.floor(value / 3600);
  const minutes = Math.floor((value % 3600) / 60);
  const secs = value % 60;
  return hours > 0 ? `${hours}:${pad2(minutes)}:${pad2(secs)}` : `${pad2(minutes)}:${pad2(secs)}`;
}
function formatLongClock(seconds) {
  const value = Math.max(0, Math.floor(seconds));
  return `${pad2(Math.floor(value / 3600))}:${pad2(Math.floor((value % 3600) / 60))}:${pad2(value % 60)}`;
}
function formatRange(startInteger, endInteger, withSeconds = false) {
  const start = Math.max(0, Math.floor(startInteger));
  const end = Math.max(start, Math.floor(endInteger));
  if (!withSeconds) return `${minutesToLabel(start)}–${minutesToLabel(end)}`;
  const endSeconds = end % 60;
  return `${minutesToLabel(start)}–${minutesToLabel(end)}${endSeconds ? `:${pad2(endSeconds)}` : ''}`;
}
function hashString(value) {
  let hash = 2166136261;
  for (let index = 0; index < value.length; index += 1) {
    hash ^= value.charCodeAt(index);
    hash = Math.imul(hash, 16777619);
  }
  return hash >>> 0;
}

const ACTIVITIES = {
  read: { name: '阅读', color: '#6b8d7b', className: 'positive' },
  write: { name: '写作', color: '#8a78a8', className: 'positive' },
  train: { name: '运动', color: '#b38a5b', className: 'leisure' },
  reply: { name: '沟通', color: '#7c91a3', className: 'neutral' },
  organize: { name: '整理', color: '#999999', className: 'neutral' },
  browse: { name: '浏览', color: '#a66b6b', className: 'negative' }
};
const ACTIVITY_ORDER = ['read', 'write', 'train', 'reply', 'organize', 'browse'];
let settingsTags = ACTIVITY_ORDER.map((key) => ({
  id: key,
  name: ACTIVITIES[key].name,
  color: ACTIVITIES[key].color,
  className: ACTIVITIES[key].className
}));
let nextTagId = 1;
const CLASSES = [
  { key: 'positive', label: '正向', color: '#6b8d7b' },
  { key: 'neutral', label: '中性', color: '#929292' },
  { key: 'negative', label: '负向', color: '#a66b6b' },
  { key: 'leisure', label: '休闲', color: '#b38a5b' },
  { key: 'legacy', label: '未分类', color: '#c3c3c3' }
];
const TITLE_POOL = [
  { activityKey: 'read', title: '《人类简史》第 2 章' },
  { activityKey: 'read', title: '论文精读：注意力机制' },
  { activityKey: 'write', title: '整理本周复盘' },
  { activityKey: 'write', title: '写给明天的三条提醒' },
  { activityKey: 'train', title: '力量训练' },
  { activityKey: 'train', title: '晚饭后散步' },
  { activityKey: 'reply', title: '回复设计反馈' },
  { activityKey: 'reply', title: '同步项目进展' },
  { activityKey: 'organize', title: '梳理下周计划' },
  { activityKey: 'organize', title: '清空收件箱' },
  { activityKey: 'browse', title: '浏览行业资讯' }
];

function makeActivityRecord(activityKey, title) {
  const activity = ACTIVITIES[activityKey];
  return {
    activityKey,
    activity: activity.name,
    title,
    color: activity.color,
    className: activity.className
  };
}

function activityTag(activityKey) {
  return settingsTags.find((tag) => tag.id === activityKey) || {
    id: activityKey,
    name: ACTIVITIES[activityKey]?.name || '未分类',
    color: ACTIVITIES[activityKey]?.color || '#999999',
    className: ACTIVITIES[activityKey]?.className || 'legacy'
  };
}

const generatedRecordCache = new Map();
const generatedPlanCache = new Map();
const extraRecords = {};
const extraPlans = {};
const extraNotes = {};
let baseRecordsToday = [
  {
    id: 'history-today-read',
    title: '《人类简史》第 2 章',
    ...makeActivityRecord('read', '《人类简史》第 2 章'),
    start: 7 * 60 + 30,
    seconds: 3918,
    finished: true
  }
];

const notesSeed = {
  '2026-12-14': [{ time: '13:20', text: '午休后注意力不错，先把最难的一章读完了。' }],
  '2026-12-11': [{ time: '18:05', text: '周五收尾，把没做完的两件小事写进下周。' }],
  '2026-12-08': [{ time: '09:40', text: '上午的运动比咖啡有效。' }]
};

function generatedRecords(key) {
  if (generatedRecordCache.has(key)) return generatedRecordCache.get(key);
  const date = parseKey(key);
  if (date > TODAY) {
    generatedRecordCache.set(key, []);
    return [];
  }
  const seed = hashString(key);
  const weekday = date.getDay();
  const chance = seed % 100;
  let count = chance < 19 ? 0 : chance < 68 ? 1 : 2;
  if (weekday === 0 || weekday === 6) count = Math.min(count, 1);
  const records = [];
  for (let index = 0; index < count; index += 1) {
    const pick = hashString(`${key}-title-${index}`) % TITLE_POOL.length;
    const template = TITLE_POOL[pick];
    const activity = ACTIVITIES[template.activityKey];
    const start = index === 0
      ? 8 * 60 + (hashString(`${key}-start-${index}`) % 180)
      : 14 * 60 + (hashString(`${key}-start-${index}`) % 210);
    const duration = 25 + (hashString(`${key}-duration-${index}`) % 75);
    records.push({
      id: `gen-${key}-${index}`,
      title: template.title,
      activityKey: template.activityKey,
      activity: activity.name,
      color: activity.color,
      className: activity.className,
      start,
      seconds: duration * 60,
      finished: true
    });
  }
  generatedRecordCache.set(key, records);
  return records;
}

function generatedPlans(key) {
  if (generatedPlanCache.has(key)) return generatedPlanCache.get(key);
  const date = parseKey(key);
  const plans = [];
  if (key === TODAY_KEY) {
    plans.push(
      {
        id: 'plan-today-1',
        title: '回复设计反馈',
        ...makeActivityRecord('reply', '回复设计反馈'),
        status: '待办',
        start: 16 * 60,
        seconds: 60 * 60
      },
      {
        id: 'plan-today-2',
        title: '力量训练',
        ...makeActivityRecord('train', '力量训练'),
        status: '待办',
        start: 19 * 60 + 30,
        seconds: 60 * 60
      }
    );
    generatedPlanCache.set(key, plans);
    return plans;
  }
  const seed = hashString(`${key}-plan`);
  if (seed % 100 < 37) {
    const pick = hashString(`${key}-plan-title`) % TITLE_POOL.length;
    const template = TITLE_POOL[pick];
    const activity = ACTIVITIES[template.activityKey];
    let status = '待办';
    if (date < TODAY) {
      const roll = seed % 10;
      status = roll < 5 ? '完成' : roll === 5 ? '顺延' : '待办';
    }
    plans.push({
      id: `gen-plan-${key}-0`,
      title: template.title,
      activityKey: template.activityKey,
      activity: activity.name,
      color: activity.color,
      className: activity.className,
      status,
      start: 15 * 60 + (hashString(`${key}-plan-start`) % 210),
      seconds: 45 * 60
    });
  }
  generatedPlanCache.set(key, plans);
  return plans;
}

function currentTasksForDate(key) {
  if (key !== TODAY_KEY) return [];
  return tasks
    .filter((task) => task.status === 'running' || task.status === 'paused')
    .map((task) => {
      const activity = ACTIVITIES[task.activityKey];
      return {
        id: `session-${task.id}`,
        taskId: task.id,
        title: task.title,
        activityKey: task.activityKey,
        activity: activity.name,
        color: activity.color,
        className: activity.className,
        start: task.sessionStart ?? MOCK_NOW_MINUTES,
        seconds: Math.round(task.elapsed),
        running: task.status === 'running',
        paused: task.status === 'paused',
        finished: false
      };
    });
}

function recordsForDate(key) {
  const records = key === TODAY_KEY
    ? [...baseRecordsToday]
    : [...generatedRecords(key)];
  records.push(...currentTasksForDate(key));
  records.push(...(extraRecords[key] || []));
  return records;
}

function plansForDate(key) {
  return [...generatedPlans(key), ...(extraPlans[key] || [])];
}

function notesForDate(key) {
  return [...(notesSeed[key] || []), ...(extraNotes[key] || [])];
}

function focusSecondsForDate(key) {
  if (isFutureKey(key)) return 0;
  return recordsForDate(key).reduce((sum, record) => sum + Math.max(0, record.seconds), 0);
}

function taskTotalSecondsForDate(key) {
  return recordsForDate(key).reduce((sum, record) => sum + Math.max(0, record.seconds), 0);
}

function currentClassTotals(key) {
  const totals = Object.fromEntries(CLASSES.map((item) => [item.key, 0]));
  recordsForDate(key).forEach((record) => {
    const className = CLASSES.some((item) => item.key === record.className)
      ? record.className
      : 'legacy';
    totals[className] += Math.max(0, record.seconds);
  });
  return totals;
}

function chipTask() {
  const running = tasks.find((task) => task.status === 'running');
  if (running) return running;
  const selected = tasks.find((task) => task.id === state.selectedTaskId);
  if (selected && selected.status === 'paused') return selected;
  return tasks.find((task) => task.status === 'paused') || null;
}

function selectedTask() {
  return tasks.find((task) => task.id === state.selectedTaskId) || tasks[0] || null;
}

function plannedState(key, status) {
  if (status === '待办') return '待办';
  if (status === '完成') return '完成';
  if (status === '顺延') return '顺延';
  return status;
}

function initialTasks() {
  const timerQuery = params.get('timer');
  const readStatus = timerQuery === 'none' ? 'pending' : timerQuery === 'paused' ? 'paused' : 'running';
  const writeStatus = params.get('paused') === '0' ? 'pending' : 'paused';
  return [
    {
      id: 'read',
      title: '《人类简史》第 3 章',
      activityKey: 'read',
      status: readStatus,
      elapsed: readStatus === 'pending' ? 0 : 1122,
      totalSeconds: 52 * 60 + 18,
      sessionStart: readStatus === 'pending' ? null : 13 * 60 + 59,
      mode: 'countup',
      targetMinutes: null
    },
    {
      id: 'write',
      title: '整理本周复盘',
      activityKey: 'write',
      status: writeStatus,
      elapsed: writeStatus === 'pending' ? 0 : 1450,
      totalSeconds: 24 * 60 + 10,
      sessionStart: writeStatus === 'pending' ? null : 9 * 60 + 30,
      mode: 'countdown',
      targetMinutes: 45
    },
    {
      id: 'train',
      title: '力量训练',
      activityKey: 'train',
      status: 'pending',
      elapsed: 0,
      totalSeconds: 38 * 60,
      sessionStart: null,
      mode: 'countup',
      targetMinutes: null
    },
    {
      id: 'reply',
      title: '回复设计反馈',
      activityKey: 'reply',
      status: 'pending',
      elapsed: 0,
      totalSeconds: 0,
      sessionStart: null,
      mode: 'countup',
      targetMinutes: null
    }
  ];
}

function initialSelectedTaskId() {
  const requested = params.get('selected');
  if (requested && tasks.some((task) => task.id === requested)) return requested;
  return 'read';
}

function defaultDraft(tab) {
  if (tab === 'plan') {
    return { title: '', activityKey: '', date: TODAY_KEY, start: '09:00', end: '10:00', note: '' };
  }
  if (tab === 'record') {
    return { activityKey: '', description: '', date: TODAY_KEY, start: '09:00', end: '10:00', note: '' };
  }
  if (tab === 'note') {
    return { date: TODAY_KEY, time: '09:00', text: '' };
  }
  return { activityKey: '', description: '', mode: 'countup', minutes: '25' };
}

const state = {
  page: params.get('page') || 'calendar',
  calView: params.get('cal') || 'month',
  calDate: params.get('date') || TODAY_KEY,
  dayDrawer: params.get('drawer') === 'day' ? true : false,
  taskDrawer: params.get('drawer') === 'task',
  selectedTaskId: 'read',
  receipt: null,
  modal: null,
  createTab: params.get('tab') || 'task',
  createDrafts: {
    task: defaultDraft('task'),
    plan: defaultDraft('plan'),
    record: defaultDraft('record'),
    note: defaultDraft('note')
  },
  createDirty: { task: false, plan: false, record: false, note: false },
  createError: '',
  createSeed: null,
  selection: null,
  dragPreview: null,
  hoverSlot: null,
  recordDate: params.get('date') || TODAY_KEY,
  recordSearch: '',
  expandedRecord: null,
  analysisScope: params.get('scope') === 'habits' ? 'habits' : 'time',
  analysisPeriod: Number(params.get('period') || 30),
  expandedAnalysisDay: null,
  settingsTagForm: false,
  tagEditor: null,
  pinClock: true,
  completionSound: true,
  dailyGoal: '120',
  frozen: params.get('freeze') === '1',
  lastScrollTop: 0
};

let tasks = initialTasks();
state.selectedTaskId = initialSelectedTaskId();
state.page = ['calendar', 'focus', 'records', 'analysis', 'settings'].includes(state.page)
  ? state.page
  : 'calendar';
state.calView = ['month', 'day', 'week', 'year'].includes(state.calView) ? state.calView : 'month';
if (params.get('select') === '1') {
  const start = 9 * 60;
  state.selection = { dateKey: state.calDate, start, end: start + 90 };
}
if (params.get('dialog') === 'create' || params.get('create') === '1') {
  const tab = ['task', 'plan', 'record', 'note'].includes(state.createTab) ? state.createTab : 'task';
  state.modal = { tab };
  state.createTab = tab;
  state.createSeed = null;
  if (tab !== 'task') state.createDrafts[tab] = defaultDraft(tab);
  if (tab === 'record' && params.get('select') === '1') {
    state.createDrafts.record = {
      ...state.createDrafts.record,
      date: state.calDate,
      start: '09:00',
      end: '10:30'
    };
  }
}
if (params.get('receipt') === '1') {
  const task = tasks.find((item) => item.id === 'read');
  if (task) {
    baseRecordsToday.push({
      id: 'session-finished-read',
      title: task.title,
      ...makeActivityRecord(task.activityKey, task.title),
      start: 13 * 60 + 59,
      seconds: 1122,
      finished: true
    });
    state.receipt = {
      taskId: task.id,
      title: task.title,
      activityKey: task.activityKey,
      seconds: 1122,
      mode: task.mode,
      targetMinutes: task.targetMinutes
    };
    task.elapsed = 0;
    task.status = 'pending';
    task.sessionStart = null;
    state.selectedTaskId = task.id;
  }
}

if (params.get('expanded') === '1') {
  state.expandedRecord = 'history-today-read';
}
if (params.get('analysisExpanded') === '1') {
  state.expandedAnalysisDay = TODAY_KEY;
}
