const PAGE_IDS = ['calendar', 'focus', 'records', 'analysis', 'settings'];

function renderHeader() {
  document.querySelectorAll('.nav-link').forEach((button) => {
    button.classList.toggle('active', button.dataset.nav === state.page);
  });

  const chip = chipTask();
  const timerChip = document.getElementById('timerChip');
  timerChip.hidden = !chip;
  timerChip.classList.toggle('is-current', state.page === 'focus');
  timerChip.classList.toggle('is-running', Boolean(chip && chip.status === 'running'));
  timerChip.classList.toggle('is-paused', Boolean(chip && chip.status === 'paused'));
  if (chip) {
    const isCountdown = chip.mode === 'countdown' && chip.targetMinutes;
    const seconds = isCountdown
      ? Math.max(0, chip.targetMinutes * 60 - chip.elapsed)
      : chip.elapsed;
    document.getElementById('timerChipState').textContent = chip.status === 'running' ? '计时中' : '已暂停';
    document.getElementById('timerChipTime').textContent = formatCompactClock(seconds);
    document.getElementById('timerChipOpen').title = `${ACTIVITIES[chip.activityKey].name} · ${chip.title}`;
    document.getElementById('timerChipPause').setAttribute(
      'aria-label',
      chip.status === 'running' ? '暂停计时' : '继续计时'
    );
    document.getElementById('timerChipPause').title = chip.status === 'running' ? '暂停计时' : '继续计时';
    document.getElementById('timerChipIcon').setAttribute(
      'href',
      chip.status === 'running' ? '#i-pause' : '#i-play'
    );
  }

  const tasksButton = document.getElementById('tasksButton');
  tasksButton.hidden = state.page === 'focus';
  tasksButton.classList.toggle('active', state.taskDrawer);
  document.getElementById('taskCount').textContent = String(tasks.length);
  document.getElementById('settingsButton').classList.toggle('active', state.page === 'settings');
}

function renderNow() {
  renderHeader();
  PAGE_IDS.forEach((page) => {
    const element = document.getElementById(`page-${page}`);
    element.classList.toggle('active', page === state.page);
  });
  if (state.page === 'calendar') renderCalendarPage();
  if (state.page === 'focus') renderFocusPage();
  if (state.page === 'records') renderRecordsPage();
  if (state.page === 'analysis') renderAnalysisPage();
  if (state.page === 'settings') renderSettingsPage();
  renderDrawers();
  renderModal();
}

function showToast(message, duration = 2400) {
  const root = document.getElementById('toastRoot');
  const toast = document.createElement('div');
  toast.className = 'toast';
  toast.textContent = message;
  root.appendChild(toast);
  window.setTimeout(() => toast.remove(), duration);
}

function renderDrawers() {
  const root = document.getElementById('drawerRoot');
  if (state.taskDrawer) {
    root.innerHTML = renderTaskDrawer();
    return;
  }
  if (state.dayDrawer) {
    root.innerHTML = renderDayDrawer();
    return;
  }
  root.innerHTML = '';
}

function activePageScroll() {
  const page = document.getElementById(`page-${state.page}`);
  return page ? page.scrollTop : 0;
}

function setActivePageScroll(value) {
  const page = document.getElementById(`page-${state.page}`);
  if (page) page.scrollTop = value;
}
