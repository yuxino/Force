//! Foreground-activity sampling for the local usage tracker.
//!
//! Tracking is opt-in and stays on the device: the sampler records only the
//! foreground application, its window title when the platform grants access,
//! the system-wide idle time and a timestamp. It never reads keyboard input or
//! window contents. A background worker produces samples once per second while
//! enabled; the UI drains them and persists confirmed intervals separately.

use std::panic::AssertUnwindSafe;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// Production sampling cadence while tracking is enabled.
const SAMPLE_INTERVAL: Duration = Duration::from_secs(1);

/// Cap the undrained backlog so a stalled UI cannot grow memory without bound.
/// Five minutes is far beyond the recorder's gap threshold, so samples dropped
/// here could not have become part of a continuous interval anyway.
const MAX_QUEUED_SAMPLES: usize = 300;

// `force-core` validates 200/200/500 characters and rejects control characters.
#[cfg(any(target_os = "macos", target_os = "windows", test))]
const MAX_APP_ID_CHARS: usize = 200;
#[cfg(any(target_os = "macos", target_os = "windows", test))]
const MAX_APP_NAME_CHARS: usize = 200;
#[cfg(any(target_os = "macos", target_os = "windows", test))]
const MAX_WINDOW_TITLE_CHARS: usize = 500;

/// One foreground observation. `captured_at` is a Unix epoch timestamp in
/// whole seconds; `idle_seconds` is whole seconds of system-wide input idle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct UsageSample {
    pub app_id: String,
    pub app_name: String,
    pub window_title: String,
    pub idle_seconds: i64,
    pub captured_at: i64,
}

/// Whether this process may read window titles from the current OS session.
///
/// This is independent from foreground-application sampling: macOS can record
/// applications without Screen Recording access. `Unsupported` means the
/// platform has no sampler at all (Linux) and therefore no title access either.
#[allow(dead_code)] // Not every target constructs every variant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WindowTitleAccess {
    Granted,
    Denied,
    Unsupported,
}

type SampleFn = Box<dyn FnMut() -> Option<UsageSample> + Send + 'static>;
type SourceFactory = Box<dyn FnMut() -> SampleFn + Send + 'static>;

/// Creates the real platform sampler. Calling it is cheap and never touches
/// user activity; only the sampling worker calls the returned function.
fn default_sample_source() -> SampleFn {
    Box::new(platform::capture_sample)
}

/// Samples captured by the worker and not yet drained by the UI.
///
/// The queue outlives an individual worker so disabling tracking never drops
/// samples that were captured just before the pause; the next `drain` after
/// disabling still returns them.
struct SampleQueue {
    inner: Mutex<Vec<UsageSample>>,
}

impl SampleQueue {
    fn new() -> Self {
        Self {
            inner: Mutex::new(Vec::new()),
        }
    }

    fn push(&self, sample: UsageSample) {
        let mut queue = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if queue.len() >= MAX_QUEUED_SAMPLES {
            let overflow = queue.len() - MAX_QUEUED_SAMPLES + 1;
            queue.drain(..overflow);
        }
        queue.push(sample);
    }

    fn take(&self) -> Vec<UsageSample> {
        let mut queue = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        std::mem::take(&mut *queue)
    }
}

/// Stop signal shared with one sampling worker. The condition variable wakes
/// the worker immediately when the UI pauses tracking, so disabling does not
/// have to wait for the rest of a one-second sampling interval.
struct WorkerControl {
    stopped: Mutex<bool>,
    wake: Condvar,
}

impl WorkerControl {
    fn new() -> Self {
        Self {
            stopped: Mutex::new(false),
            wake: Condvar::new(),
        }
    }

    fn is_stopped(&self) -> bool {
        *self
            .stopped
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Sleep until the next tick or a stop request; returns `true` when the
    /// worker should exit.
    fn wait_for_stop(&self, interval: Duration) -> bool {
        let stopped = self
            .stopped
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if *stopped {
            return true;
        }
        let (stopped, _) = self
            .wake
            .wait_timeout(stopped, interval)
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *stopped
    }

    fn stop(&self) {
        *self
            .stopped
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = true;
        self.wake.notify_all();
    }
}

/// Runs one sampling worker. Platform failures surface as `None` samples and
/// are skipped; a panicking sampler is contained so the worker keeps running.
fn sample_loop(
    control: Arc<WorkerControl>,
    mut source: SampleFn,
    interval: Duration,
    queue: Arc<SampleQueue>,
) {
    loop {
        if control.is_stopped() {
            return;
        }
        if let Ok(Some(sample)) = std::panic::catch_unwind(AssertUnwindSafe(&mut source)) {
            queue.push(sample);
        }
        if control.wait_for_stop(interval) {
            return;
        }
    }
}

/// Owns the optional background sampler and its undrained sample queue.
///
/// A new tracker is disabled and does not sample. Enabling starts one named
/// worker; disabling signals it to stop and joins it before returning.
pub(crate) struct UsageTracker {
    enabled: bool,
    interval: Duration,
    samples: Arc<SampleQueue>,
    worker: Option<(Arc<WorkerControl>, JoinHandle<()>)>,
    source_factory: SourceFactory,
}

impl UsageTracker {
    pub(crate) fn new() -> Self {
        Self::with_source_factory(Box::new(default_sample_source), SAMPLE_INTERVAL)
    }

    fn with_source_factory(source_factory: SourceFactory, interval: Duration) -> Self {
        Self {
            enabled: false,
            interval,
            samples: Arc::new(SampleQueue::new()),
            worker: None,
            source_factory,
        }
    }

    /// Enables or disables sampling. Safe to call repeatedly: enabling while
    /// enabled and disabling while disabled are no-ops.
    pub(crate) fn set_enabled(&mut self, enabled: bool) {
        if enabled {
            self.start();
        } else {
            self.stop();
        }
    }

    pub(crate) fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Takes every queued sample without waiting for the worker. Samples
    /// captured just before a pause remain available after `set_enabled(false)`.
    pub(crate) fn drain(&mut self) -> Vec<UsageSample> {
        self.samples.take()
    }

    fn start(&mut self) {
        if self.enabled {
            return;
        }
        let control = Arc::new(WorkerControl::new());
        let worker_control = Arc::clone(&control);
        let queue = Arc::clone(&self.samples);
        let source = (self.source_factory)();
        let interval = self.interval;
        let spawned = thread::Builder::new()
            .name("force-usage-tracker".to_owned())
            .spawn(move || sample_loop(worker_control, source, interval, queue));
        match spawned {
            Ok(handle) => {
                self.worker = Some((control, handle));
                self.enabled = true;
            }
            Err(_) => {
                // A failed spawn must not let the session claim tracking is
                // active; the next tick simply retries.
                self.worker = None;
                self.enabled = false;
            }
        }
    }

    fn stop(&mut self) {
        self.enabled = false;
        if let Some((control, handle)) = self.worker.take() {
            control.stop();
            // The worker polls its stop flag between samples and is woken from
            // its sleep by the condition variable, so this join is short.
            let _ = handle.join();
        }
    }

    #[cfg(all(test, feature = "ui-test-support"))]
    pub(crate) fn queue_sample(&self, sample: UsageSample) {
        self.samples.push(sample);
    }

    #[cfg(test)]
    fn queued_len(&self) -> usize {
        self.samples
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .len()
    }
}

impl Drop for UsageTracker {
    fn drop(&mut self) {
        self.stop();
    }
}

impl Default for UsageTracker {
    fn default() -> Self {
        Self::new()
    }
}

/// Reports whether window titles can currently be read on this platform.
// Only the non-test runtime sync asks the host for permission; test builds
// substitute synthetic usage state and must not inspect the developer's apps.
#[cfg_attr(test, allow(dead_code))]
pub(crate) fn window_title_access() -> WindowTitleAccess {
    platform::window_title_access()
}

/// Opens the OS privacy pane where Screen Recording can be granted.
///
/// On macOS, if capture access is not granted yet, Force first asks the system
/// to register it for Screen Recording (which is the only place the system
/// prompt may appear) and then opens the Screen Recording pane. This is solely
/// a user-initiated action; the sampling worker never requests access. A no-op
/// on platforms where window titles need no authorization.
pub(crate) fn open_window_title_settings() {
    platform::open_window_title_settings();
}

/// Returns the application's icon as PNG bytes for the Usage page. The icon
/// is cached per app id, including misses, so the page can call this while
/// refreshing without repeatedly asking the OS. Test binaries never touch the
/// host's application icons.
#[cfg(all(not(test), target_os = "macos"))]
pub(crate) fn app_icon_png(app_id: &str) -> Option<Vec<u8>> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};

    static CACHE: OnceLock<Mutex<HashMap<String, Option<Vec<u8>>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(cached) = cache
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .get(app_id)
    {
        return cached.clone();
    }
    let icon = platform::app_icon_png(app_id);
    cache
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .insert(app_id.to_owned(), icon.clone());
    icon
}

#[cfg(not(all(not(test), target_os = "macos")))]
pub(crate) fn app_icon_png(app_id: &str) -> Option<Vec<u8>> {
    let _ = app_id;
    None
}

/// macOS system UI helpers that can become frontmost while the user handles a
/// permission prompt or switches Spaces. They are not user applications, so
/// they never become usage rows. User-facing Apple apps such as System
/// Settings or Safari are intentionally not listed here.
#[cfg(any(target_os = "macos", test))]
fn is_excluded_macos_bundle(bundle_id: &str) -> bool {
    matches!(
        bundle_id,
        "com.apple.universalAccessAuthWarn"
            | "com.apple.loginwindow"
            | "com.apple.dock"
            | "com.apple.controlcenter"
            | "com.apple.notificationcenterui"
            | "com.apple.Spotlight"
            | "com.apple.WindowManager"
            | "com.apple.ScreenSaver.Engine"
            | "com.apple.screensaver.loginwindow"
            | "com.apple.CoreServicesUIAgent"
            | "com.apple.UserNotificationCenter"
            | "com.apple.SecurityAgent"
            | "com.apple.coreservices.uiagent"
    )
}

/// Windows system processes and shell helpers are never useful usage rows.
/// `app_id` is the lowercased executable file name produced by
/// [`windows_identity`]. User-facing tools such as Explorer, cmd, PowerShell
/// and Windows Terminal stay tracked.
#[cfg(any(target_os = "windows", test))]
fn is_excluded_windows_process(app_id: &str) -> bool {
    matches!(
        app_id,
        "system.exe"
            | "registry"
            | "memcompression"
            | "searchhost.exe"
            | "textinputhost.exe"
            | "startmenuexperiencehost.exe"
            | "shellexperiencehost.exe"
            | "lockapp.exe"
            | "applicationframehost.exe"
            | "backgroundtaskhost.exe"
            | "runtimebroker.exe"
            | "securityhealthsystray.exe"
            | "securityhealthservice.exe"
            | "widgets.exe"
            | "widgetservice.exe"
            | "phoneexperiencehost.exe"
            | "dwm.exe"
            | "winlogon.exe"
            | "logonui.exe"
            | "consent.exe"
    )
}

#[cfg(any(target_os = "macos", target_os = "windows", test))]
struct RawSample {
    app_id: String,
    app_name: String,
    window_title: String,
    idle_seconds: i64,
}

/// Trim, replace control characters or whitespace runs with single spaces and
/// cap the value at `max_chars` characters. The result never contains a NUL or
/// any other control character, so `force-core` accepts it.
#[cfg(any(target_os = "macos", target_os = "windows", test))]
fn clean_and_truncate(raw: &str, max_chars: usize) -> String {
    let mut cleaned = String::with_capacity(raw.len().min(max_chars * 4));
    let mut pending_space = false;
    for ch in raw.chars() {
        if ch.is_control() || ch.is_whitespace() {
            pending_space = !cleaned.is_empty();
        } else {
            if pending_space {
                cleaned.push(' ');
                pending_space = false;
            }
            cleaned.push(ch);
        }
    }
    if cleaned.chars().count() > max_chars {
        cleaned = cleaned.chars().take(max_chars).collect();
        while cleaned.ends_with(' ') {
            cleaned.pop();
        }
    }
    cleaned
}

/// Validates and cleans a raw observation, then stamps it with the current
/// Unix time. Samples without an application identity are discarded.
#[cfg(any(target_os = "macos", target_os = "windows", test))]
fn finalize_sample(raw: RawSample) -> Option<UsageSample> {
    let app_id = clean_and_truncate(&raw.app_id, MAX_APP_ID_CHARS);
    let app_name = clean_and_truncate(&raw.app_name, MAX_APP_NAME_CHARS);
    if app_id.is_empty() || app_name.is_empty() {
        return None;
    }
    let window_title = clean_and_truncate(&raw.window_title, MAX_WINDOW_TITLE_CHARS);
    Some(UsageSample {
        app_id,
        app_name,
        window_title,
        idle_seconds: raw.idle_seconds.max(0),
        captured_at: unix_now(),
    })
}

#[cfg(any(target_os = "macos", target_os = "windows", test))]
fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs() as i64)
        .unwrap_or(0)
}

/// Convert an idle interval to whole seconds; invalid or negative platform
/// values degrade to zero instead of failing the sample.
#[cfg(any(target_os = "macos", test))]
fn idle_seconds_from_interval(seconds: f64) -> i64 {
    if seconds.is_finite() && seconds > 0.0 {
        seconds.floor() as i64
    } else {
        0
    }
}

/// Decode a UTF-16 buffer, stopping at a NUL terminator. Unpaired surrogates
/// become the replacement character rather than invalid data.
#[cfg(any(target_os = "windows", test))]
fn utf16_to_string(units: &[u16]) -> String {
    let end = units
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(units.len());
    String::from_utf16_lossy(&units[..end])
}

/// Strip a trailing `.exe` (any ASCII case) from an executable file name.
#[cfg(any(target_os = "windows", test))]
fn strip_exe_suffix(file_name: &str) -> &str {
    const SUFFIX: &str = ".exe";
    let Some(split) = file_name.len().checked_sub(SUFFIX.len()) else {
        return file_name;
    };
    if split > 0
        && file_name.is_char_boundary(split)
        && file_name[split..].eq_ignore_ascii_case(SUFFIX)
    {
        &file_name[..split]
    } else {
        file_name
    }
}

/// Derive a stable application id and display name from a Windows executable
/// path: `app_id` is the lowercased executable file name, `app_name` is the
/// same name without its `.exe` suffix.
#[cfg(any(target_os = "windows", test))]
fn windows_identity(path: &str) -> Option<(String, String)> {
    let file_name = path.trim().rsplit(['\\', '/']).next()?.trim();
    if file_name.is_empty() {
        return None;
    }
    let app_id = file_name.to_lowercase();
    let stem = strip_exe_suffix(file_name);
    let app_name = if stem.is_empty() { file_name } else { stem };
    Some((app_id, app_name.to_owned()))
}

#[cfg(target_os = "macos")]
mod platform {
    use super::*;
    use objc2::rc::autoreleasepool;
    use objc2_app_kit::{
        NSApplicationActivationPolicy, NSBitmapImageFileType, NSBitmapImageRep, NSWorkspace,
    };
    use objc2_core_foundation::{CFDictionary, CFNumber, CFString, CFType};
    use objc2_core_graphics::{
        CGEventSource, CGEventSourceStateID, CGEventType, CGPreflightScreenCaptureAccess,
        CGRequestScreenCaptureAccess, CGWindowListCopyWindowInfo, CGWindowListOption,
        kCGNullWindowID, kCGWindowLayer, kCGWindowName, kCGWindowOwnerPID,
    };
    use objc2_foundation::{NSDictionary, NSString, NSURL};

    const SCREEN_RECORDING_SETTINGS_URL: &str =
        "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture";

    // CGEventTypes.h defines `kCGAnyInputEventType` as `(CGEventType)(~0)`.
    // objc2-core-graphics 0.3.2 skips binding that alias, so spell it out.
    const ANY_INPUT_EVENT_TYPE: CGEventType = CGEventType(u32::MAX);

    pub(super) fn window_title_access() -> WindowTitleAccess {
        if CGPreflightScreenCaptureAccess() {
            WindowTitleAccess::Granted
        } else {
            WindowTitleAccess::Denied
        }
    }

    pub(super) fn open_window_title_settings() {
        // Explicit user action only: when Force is not registered yet, ask
        // macOS to record the request (and show its prompt) before jumping to
        // the Screen Recording pane. Repeated calls are safe once registered;
        // the sampling worker never calls this and never prompts on its own.
        if !CGPreflightScreenCaptureAccess() {
            let _ = CGRequestScreenCaptureAccess();
        }
        let Some(url) = NSURL::URLWithString(&NSString::from_str(SCREEN_RECORDING_SETTINGS_URL))
        else {
            return;
        };
        let _ = NSWorkspace::sharedWorkspace().openURL(&url);
    }

    pub(super) fn capture_sample() -> Option<UsageSample> {
        // AppKit may hand back autoreleased objects; drain them once per
        // sample because this worker is not the main thread and has no pool.
        autoreleasepool(|_| capture_sample_inner())
    }

    #[cfg_attr(test, allow(dead_code))]
    pub(super) fn app_icon_png(app_id: &str) -> Option<Vec<u8>> {
        autoreleasepool(|_| app_icon_png_inner(app_id))
    }

    #[cfg_attr(test, allow(dead_code))]
    fn app_icon_png_inner(app_id: &str) -> Option<Vec<u8>> {
        let workspace = NSWorkspace::sharedWorkspace();
        let url = workspace.URLForApplicationWithBundleIdentifier(&NSString::from_str(app_id))?;
        let path = url.path()?;
        let icon = workspace.iconForFile(&path);
        let tiff = icon.TIFFRepresentation()?;
        let bitmap = NSBitmapImageRep::imageRepWithData(&tiff)?;
        let properties = NSDictionary::new();
        let png = unsafe {
            bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &properties)
        }?;
        let bytes = png.to_vec();
        if bytes.is_empty() { None } else { Some(bytes) }
    }

    fn capture_sample_inner() -> Option<UsageSample> {
        let workspace = NSWorkspace::sharedWorkspace();
        let app = workspace.frontmostApplication()?;
        // Only a regular app (one with a normal app presence) counts as the
        // foreground application. Accessory/prohibited helpers are system
        // processes, permission prompts or background agents, not user work.
        if app.activationPolicy() != NSApplicationActivationPolicy::Regular {
            return None;
        }
        let bundle_id = app
            .bundleIdentifier()
            .map(|value| value.to_string())
            .unwrap_or_default();
        if is_excluded_macos_bundle(&bundle_id) {
            return None;
        }
        let localized_name = app
            .localizedName()
            .map(|value| value.to_string())
            .unwrap_or_default();
        let pid = app.processIdentifier();
        let window_title = if screen_capture_granted() {
            window_title_for_pid(pid)
        } else {
            String::new()
        };
        let app_id = if bundle_id.trim().is_empty() {
            localized_name.clone()
        } else {
            bundle_id
        };
        let app_name = if localized_name.trim().is_empty() {
            app_id.clone()
        } else {
            localized_name
        };
        finalize_sample(RawSample {
            app_id,
            app_name,
            window_title,
            idle_seconds: current_idle_seconds(),
        })
    }

    fn screen_capture_granted() -> bool {
        matches!(window_title_access(), WindowTitleAccess::Granted)
    }

    /// Whole seconds since the last user input of any type, or zero when the
    /// system cannot report it.
    fn current_idle_seconds() -> i64 {
        let seconds = CGEventSource::seconds_since_last_event_type(
            CGEventSourceStateID::HIDSystemState,
            ANY_INPUT_EVENT_TYPE,
        );
        idle_seconds_from_interval(seconds)
    }

    /// First on-screen, layer-0 window owned by `pid`, front to back. Without
    /// Screen Recording access macOS omits window names, so this is empty.
    fn window_title_for_pid(pid: i32) -> String {
        let options =
            CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements;
        let Some(windows) = CGWindowListCopyWindowInfo(options, kCGNullWindowID) else {
            return String::new();
        };
        // CGWindowListCopyWindowInfo returns an array of
        // CFDictionary<CFString, CFType>; the bindings expose it untyped.
        let info_list = unsafe { windows.cast_unchecked::<CFDictionary<CFString, CFType>>() };
        // The CGWindow keys are extern statics; copy their 'static references
        // out of an unsafe block before reading window metadata.
        let (owner_pid_key, layer_key, window_name_key) =
            unsafe { (kCGWindowOwnerPID, kCGWindowLayer, kCGWindowName) };
        for window in info_list.iter() {
            let info: &CFDictionary<CFString, CFType> = &window;
            if dictionary_number(info, owner_pid_key) != Some(i64::from(pid)) {
                continue;
            }
            if dictionary_number(info, layer_key) != Some(0) {
                continue;
            }
            return dictionary_string(info, window_name_key).unwrap_or_default();
        }
        String::new()
    }

    fn dictionary_number(info: &CFDictionary<CFString, CFType>, key: &CFString) -> Option<i64> {
        let value = info.get(key)?;
        let number = value.downcast::<CFNumber>().ok()?;
        number.as_i64().or_else(|| number.as_i32().map(i64::from))
    }

    fn dictionary_string(info: &CFDictionary<CFString, CFType>, key: &CFString) -> Option<String> {
        let value = info.get(key)?;
        let text = value.downcast::<CFString>().ok()?;
        Some(text.to_string())
    }
}

#[cfg(target_os = "windows")]
mod platform {
    use super::*;
    use windows_sys::Win32::{
        Foundation::{CloseHandle, HWND},
        System::{
            SystemInformation::GetTickCount,
            Threading::{
                OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
                QueryFullProcessImageNameW,
            },
        },
        UI::{
            Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO},
            WindowsAndMessaging::{
                GetForegroundWindow, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId,
            },
        },
    };

    /// `QueryFullProcessImageNameW` accepts long paths; this covers the
    /// extended path limit with room for the terminator.
    const PROCESS_PATH_UNITS: usize = 32_768;
    /// Longer captions are cut to the tracker metadata limit after decoding.
    const TITLE_BUFFER_UNITS: usize = 4096;

    pub(super) fn window_title_access() -> WindowTitleAccess {
        // Window captions need no authorization on Windows.
        WindowTitleAccess::Granted
    }

    pub(super) fn open_window_title_settings() {
        // Windows exposes window captions without an authorization step.
    }

    pub(super) fn capture_sample() -> Option<UsageSample> {
        let hwnd = unsafe { GetForegroundWindow() };
        if hwnd.is_null() {
            return None;
        }
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        if pid == 0 {
            return None;
        }
        let image_path = process_image_path(pid)?;
        let (app_id, app_name) = windows_identity(&image_path)?;
        if is_excluded_windows_process(&app_id) {
            return None;
        }
        finalize_sample(RawSample {
            app_id,
            app_name,
            window_title: foreground_window_title(hwnd),
            idle_seconds: current_idle_seconds(),
        })
    }

    fn process_image_path(pid: u32) -> Option<String> {
        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if handle.is_null() {
            return None;
        }
        let mut buffer = vec![0u16; PROCESS_PATH_UNITS];
        let mut size = buffer.len() as u32;
        let succeeded = unsafe {
            QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, buffer.as_mut_ptr(), &mut size)
        };
        let _ = unsafe { CloseHandle(handle) };
        if succeeded == 0 || size == 0 {
            return None;
        }
        let units = &buffer[..(size as usize).min(buffer.len())];
        Some(utf16_to_string(units))
    }

    fn foreground_window_title(hwnd: HWND) -> String {
        let length = unsafe { GetWindowTextLengthW(hwnd) };
        if length <= 0 {
            return String::new();
        }
        let capacity = (length as usize).saturating_add(1).min(TITLE_BUFFER_UNITS);
        let mut buffer = vec![0u16; capacity];
        let written = unsafe { GetWindowTextW(hwnd, buffer.as_mut_ptr(), capacity as i32) };
        if written <= 0 {
            return String::new();
        }
        let units = &buffer[..(written as usize).min(buffer.len())];
        utf16_to_string(units)
    }

    fn current_idle_seconds() -> i64 {
        let mut info = LASTINPUTINFO {
            cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        if unsafe { GetLastInputInfo(&mut info) } == 0 {
            return 0;
        }
        // Both values are 32-bit millisecond tick counts; wrapping subtraction
        // stays correct across the ~49.7-day rollover for realistic idle times.
        let elapsed_ms = unsafe { GetTickCount() }.wrapping_sub(info.dwTime);
        i64::from(elapsed_ms / 1000)
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod platform {
    use super::*;

    pub(super) fn window_title_access() -> WindowTitleAccess {
        WindowTitleAccess::Unsupported
    }

    pub(super) fn open_window_title_settings() {}

    pub(super) fn capture_sample() -> Option<UsageSample> {
        // Linux support is an explicit stub: no foreground application or
        // window title is collected, and enabling the tracker never panics.
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Instant;

    fn sample(
        app_id: &str,
        app_name: &str,
        window_title: &str,
        idle_seconds: i64,
        captured_at: i64,
    ) -> UsageSample {
        UsageSample {
            app_id: app_id.to_owned(),
            app_name: app_name.to_owned(),
            window_title: window_title.to_owned(),
            idle_seconds,
            captured_at,
        }
    }

    /// A tracker whose sampler yields the supplied scripted results and then
    /// `None` forever. Tests use synthetic data only; nothing touches the OS.
    fn scripted_tracker(values: Vec<Option<UsageSample>>, interval: Duration) -> UsageTracker {
        let script = Arc::new(Mutex::new(VecDeque::from(values)));
        UsageTracker::with_source_factory(
            Box::new(move || {
                let script = Arc::clone(&script);
                let source: SampleFn = Box::new(move || {
                    script
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner())
                        .pop_front()
                        .flatten()
                });
                source
            }),
            interval,
        )
    }

    fn wait_until(mut condition: impl FnMut() -> bool, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        loop {
            if condition() {
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }
            thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn tracker_is_disabled_by_default_and_does_not_sample_until_enabled() {
        assert_eq!(SAMPLE_INTERVAL, Duration::from_secs(1));

        let calls = Arc::new(AtomicUsize::new(0));
        let source_calls = Arc::clone(&calls);
        let mut tracker = UsageTracker::with_source_factory(
            Box::new(move || {
                let source_calls = Arc::clone(&source_calls);
                let source: SampleFn = Box::new(move || {
                    source_calls.fetch_add(1, Ordering::Relaxed);
                    Some(sample("com.example.app", "Example", "", 0, 10))
                });
                source
            }),
            Duration::from_millis(10),
        );

        thread::sleep(Duration::from_millis(60));
        assert!(!tracker.is_enabled());
        assert_eq!(calls.load(Ordering::Relaxed), 0);
        assert!(tracker.drain().is_empty());

        // Constructing the real tracker is also inert: it only stores a factory.
        let mut platform_tracker = UsageTracker::new();
        assert!(!platform_tracker.is_enabled());
        assert!(platform_tracker.drain().is_empty());
        platform_tracker.set_enabled(false);
        assert!(!platform_tracker.is_enabled());
    }

    #[test]
    fn enabling_samples_before_disable_and_drain_returns_all_samples_in_order() {
        let script = vec![
            Some(sample("com.example.a", "Alpha", "Alpha Doc", 2, 1_000)),
            Some(sample("com.example.b", "Beta", "", 3, 1_001)),
            Some(sample("com.example.a", "Alpha", "Alpha Doc", 4, 1_002)),
            Some(sample("com.example.c", "Gamma", "Gamma Doc", 5, 1_003)),
        ];
        let expected: Vec<UsageSample> = script.iter().flatten().cloned().collect();
        let mut tracker = scripted_tracker(script, Duration::from_millis(10));

        tracker.set_enabled(true);
        assert!(tracker.is_enabled());
        assert!(
            wait_until(
                || tracker.queued_len() == expected.len(),
                Duration::from_secs(2)
            ),
            "worker did not enqueue the scripted samples"
        );
        tracker.set_enabled(false);
        assert!(!tracker.is_enabled());

        // Disabling joins the worker but never discards queued samples.
        assert_eq!(tracker.drain(), expected);
        assert!(tracker.drain().is_empty());
        assert!(tracker.queued_len() == 0);
    }

    #[test]
    fn failed_samples_are_skipped_and_sampling_continues() {
        let good = sample("com.example.app", "Example", "Example — Doc", 0, 1_000);
        let mut tracker =
            scripted_tracker(vec![None, Some(good.clone())], Duration::from_millis(10));

        tracker.set_enabled(true);
        assert!(
            wait_until(|| tracker.queued_len() >= 1, Duration::from_secs(2)),
            "sampling did not recover after a failed sample"
        );
        assert_eq!(tracker.drain(), vec![good]);
        assert!(tracker.is_enabled());
        tracker.set_enabled(false);
    }

    #[test]
    fn disabling_is_prompt_idempotent_and_restartable() {
        let calls = Arc::new(AtomicUsize::new(0));
        let source_calls = Arc::clone(&calls);
        let mut tracker = UsageTracker::with_source_factory(
            Box::new(move || {
                let source_calls = Arc::clone(&source_calls);
                let source: SampleFn = Box::new(move || {
                    let index = source_calls.fetch_add(1, Ordering::Relaxed) as i64;
                    Some(sample("com.example.app", "Example", "", 0, 1_000 + index))
                });
                source
            }),
            Duration::from_secs(1),
        );

        tracker.set_enabled(true);
        tracker.set_enabled(true);
        assert!(wait_until(
            || tracker.queued_len() >= 1,
            Duration::from_secs(2)
        ));
        // The second enable is a no-op, so exactly one worker exists.
        assert_eq!(calls.load(Ordering::Relaxed), 1);

        let started = Instant::now();
        tracker.set_enabled(false);
        let elapsed = started.elapsed();
        assert!(
            elapsed < Duration::from_millis(200),
            "disabling took {elapsed:?}; expected a prompt stop"
        );
        assert!(!tracker.is_enabled());
        assert!(!tracker.drain().is_empty());

        // No worker is left behind to sample after the pause.
        let calls_after_stop = calls.load(Ordering::Relaxed);
        thread::sleep(Duration::from_millis(120));
        assert_eq!(calls.load(Ordering::Relaxed), calls_after_stop);
        assert!(tracker.drain().is_empty());

        // A disabled tracker ignores repeated disables and can be enabled again.
        tracker.set_enabled(false);
        assert!(!tracker.is_enabled());
        tracker.set_enabled(true);
        assert!(tracker.is_enabled());
        assert!(wait_until(
            || tracker.queued_len() >= 1,
            Duration::from_secs(2)
        ));
        tracker.set_enabled(false);
        let resumed = tracker.drain();
        assert!(!resumed.is_empty());
        assert!(
            resumed.iter().all(|sample| sample.captured_at > 1_000),
            "the restarted worker should produce fresh samples"
        );
    }

    #[test]
    fn clean_and_truncate_normalizes_control_characters_and_limits_length() {
        assert_eq!(
            clean_and_truncate("  Example\0 App\n\tPro  ", 200),
            "Example App Pro"
        );
        assert_eq!(clean_and_truncate(" \n\t\0 ", 200), "");
        assert_eq!(clean_and_truncate("a  b", 200), "a b");
        assert_eq!(clean_and_truncate("保留中文 App", 200), "保留中文 App");

        let long_ascii = "x".repeat(260);
        assert_eq!(
            clean_and_truncate(&long_ascii, MAX_APP_NAME_CHARS)
                .chars()
                .count(),
            MAX_APP_NAME_CHARS
        );

        let long_wide = "界".repeat(600);
        let truncated = clean_and_truncate(&long_wide, MAX_WINDOW_TITLE_CHARS);
        assert_eq!(truncated.chars().count(), MAX_WINDOW_TITLE_CHARS);
        assert_eq!(truncated, "界".repeat(MAX_WINDOW_TITLE_CHARS));

        // A cut that lands on a space never leaves trailing whitespace behind.
        assert_eq!(clean_and_truncate("abcd efgh", 5), "abcd");
        assert_eq!(clean_and_truncate("abcde fgh", 5), "abcde");
    }

    #[test]
    fn finalize_sample_cleans_fields_stamps_time_and_requires_an_identity() {
        let before = unix_now();
        let built = finalize_sample(RawSample {
            app_id: "  com.example.App \n".to_owned(),
            app_name: "Example\0App".to_owned(),
            window_title: "  Title\twith\nbreaks  ".to_owned(),
            idle_seconds: -5,
        })
        .expect("valid sample");
        let after = unix_now();

        assert_eq!(built.app_id, "com.example.App");
        assert_eq!(built.app_name, "Example App");
        assert_eq!(built.window_title, "Title with breaks");
        assert_eq!(built.idle_seconds, 0);
        assert!(built.captured_at >= before && built.captured_at <= after);

        assert!(
            finalize_sample(RawSample {
                app_id: "\0 \n".to_owned(),
                app_name: "Name".to_owned(),
                window_title: String::new(),
                idle_seconds: 0,
            })
            .is_none()
        );
        assert!(
            finalize_sample(RawSample {
                app_id: "com.example.app".to_owned(),
                app_name: " \t ".to_owned(),
                window_title: String::new(),
                idle_seconds: 0,
            })
            .is_none()
        );

        let untitled = finalize_sample(RawSample {
            app_id: "com.example.app".to_owned(),
            app_name: "Name".to_owned(),
            window_title: " \n\t ".to_owned(),
            idle_seconds: 7,
        })
        .expect("window title may be empty");
        assert_eq!(untitled.window_title, "");
        assert_eq!(untitled.idle_seconds, 7);
    }

    #[test]
    fn utf16_to_string_decodes_lossily_and_stops_at_nul() {
        assert_eq!(utf16_to_string(&[]), "");
        assert_eq!(utf16_to_string(&[0, 0x4F60]), "");

        let mut units: Vec<u16> = "记事本".encode_utf16().collect();
        units.push(0);
        units.push(b'x' as u16);
        assert_eq!(utf16_to_string(&units), "记事本");

        assert_eq!(utf16_to_string(&[0xD800, b'a' as u16]), "\u{FFFD}a");
    }

    #[test]
    fn windows_identity_uses_the_executable_file_name() {
        assert_eq!(
            windows_identity(r"C:\Users\Demo\AppData\Local\Programs\Example\Example.exe"),
            Some(("example.exe".to_owned(), "Example".to_owned()))
        );
        assert_eq!(
            windows_identity("C:/Tools/Server.EXE"),
            Some(("server.exe".to_owned(), "Server".to_owned()))
        );
        assert_eq!(
            windows_identity(r"C:\Tools\cli"),
            Some(("cli".to_owned(), "cli".to_owned()))
        );
        assert_eq!(
            windows_identity(r"C:\工具\翻译.exe"),
            Some(("翻译.exe".to_owned(), "翻译".to_owned()))
        );
        assert_eq!(windows_identity(r"C:\Tools\"), None);
        assert_eq!(windows_identity(""), None);
        assert_eq!(windows_identity("   "), None);
    }

    #[test]
    fn idle_seconds_from_interval_floors_and_rejects_invalid_values() {
        assert_eq!(idle_seconds_from_interval(0.0), 0);
        assert_eq!(idle_seconds_from_interval(0.99), 0);
        assert_eq!(idle_seconds_from_interval(12.9), 12);
        assert_eq!(idle_seconds_from_interval(-1.0), 0);
        assert_eq!(idle_seconds_from_interval(f64::NAN), 0);
        assert_eq!(idle_seconds_from_interval(f64::INFINITY), 0);
    }

    #[test]
    fn system_helpers_are_excluded_but_user_apps_are_kept() {
        // Permission prompts and shell helpers never become usage rows.
        assert!(is_excluded_macos_bundle(
            "com.apple.universalAccessAuthWarn"
        ));
        assert!(is_excluded_macos_bundle("com.apple.loginwindow"));
        assert!(is_excluded_macos_bundle("com.apple.dock"));
        // Genuine apps the user opens stay tracked.
        assert!(!is_excluded_macos_bundle("com.apple.Safari"));
        assert!(!is_excluded_macos_bundle("com.apple.systempreferences"));
        assert!(!is_excluded_macos_bundle("com.example.editor"));

        for helper in [
            "system.exe",
            "registry",
            "searchhost.exe",
            "shellexperiencehost.exe",
            "applicationframehost.exe",
            "runtimebroker.exe",
        ] {
            assert!(
                is_excluded_windows_process(helper),
                "{helper} must be filtered"
            );
        }
        for app in [
            "explorer.exe",
            "cmd.exe",
            "powershell.exe",
            "windowsterminal.exe",
            "code.exe",
        ] {
            assert!(!is_excluded_windows_process(app), "{app} must stay tracked");
        }
    }

    #[test]
    fn test_builds_never_load_host_application_icons() {
        assert!(app_icon_png("com.apple.Safari").is_none());
        assert!(app_icon_png("").is_none());
    }
}
