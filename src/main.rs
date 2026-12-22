#![windows_subsystem = "windows"]

mod devices;
mod panel;
mod pet;
mod pomodoro;
mod screen;
mod settings;
mod sign;
mod sprite;
mod status;
mod surface;
mod tray;

use std::cell::RefCell;
use std::ptr::{null, null_mut};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetCapture, ReleaseCapture, SetCapture};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::core::{PCWSTR, w};

use devices::Device;
use pet::{Action, Pet, World};
use pomodoro::{Pomodoro, Question, Settings};
use screen::Screen;
use sprite::Sheet;
use surface::Surface;

const WM_DEVICES: u32 = WM_APP + 1;
const WM_READD_TRAY: u32 = WM_APP + 3;
const TIMER: usize = 1;

const POLL: Duration = Duration::from_secs(10);
const SCREEN_CHECK: Duration = Duration::from_millis(500);
/// Cạnh ô sprite và tốc độ chạy (pixel mỗi giây) ở DPI 100%.
const CELL_PX: u32 = 64;
const SPEED: f32 = 90.0;

/// Bản debug dùng tên riêng để thử được trong lúc bản đã cài đang chạy.
const INSTANCE: PCWSTR = if cfg!(debug_assertions) {
    w!("Local\\DevicePet.Debug.SingleInstance")
} else {
    w!("Local\\DevicePet.SingleInstance")
};

/// Kết quả mới nhất từ thread đọc thiết bị.
static LATEST: Mutex<Vec<Device>> = Mutex::new(Vec::new());

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

struct Windows {
    pet: HWND,
    panel: HWND,
    sign: HWND,
    buttons: HWND,
}

/// Biển đang hiện, để chỉ vẽ lại khi có gì đổi.
#[derive(PartialEq)]
struct ShownSign {
    question: Question,
    hovered: Option<usize>,
    dpi: u32,
    light: bool,
}

struct App {
    hwnd: HWND,
    panel_hwnd: HWND,
    sign_hwnd: HWND,
    buttons_hwnd: HWND,
    screen: Screen,
    sheet: Sheet,
    surface: Surface,
    icon: HICON,
    pet: Pet,
    devices: Vec<Device>,
    first_read: bool,
    alerts: status::Alerts,
    panel_visible: bool,
    pomodoro: Pomodoro,
    /// Dòng Pomodoro trên bảng và chữ của icon tray ở lần cập nhật trước.
    timer: Option<(&'static str, String)>,
    tip: Option<String>,
    sign: Option<ShownSign>,
    /// Góc và kích thước thân biển, vùng các nút trên màn hình.
    sign_at: (i32, i32),
    sign_size: (i32, i32),
    buttons: [RECT; 2],
    /// Khoảng cách từ góc ô sprite tới con trỏ lúc bắt đầu kéo.
    grip: (i32, i32),
    /// Ô, hướng và vị trí đã vẽ lần trước, để không vẽ lại khi không đổi.
    drawn: Option<(usize, bool, i32, i32)>,
    last_tick: Instant,
    last_screen_check: Instant,
    interval: u32,
}

fn main() {
    unsafe {
        let mutex = CreateMutexW(null(), 0, INSTANCE);
        if mutex.is_null() || GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        let Some(windows) = create_windows() else {
            return;
        };
        let hwnd = windows.pet;
        let Some(app) = App::new(windows) else {
            return;
        };
        tray::add(hwnd, app.icon);
        APP.set(Some(app));
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        SetTimer(hwnd, TIMER, 100, None);
        spawn_reader(hwnd);

        let mut message: MSG = std::mem::zeroed();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            if !settings::handle_keys(&message) {
                DispatchMessageW(&message);
            }
        }
    }
}

/// Các cửa sổ trong suốt và luôn nổi.
/// Bảng và thân biển để click xuyên qua. Chó và nút nhận chuột, nhưng chỉ ở pixel có hình.
unsafe fn create_windows() -> Option<Windows> {
    unsafe {
        let instance = GetModuleHandleW(null());
        let class = w!("DevicePet");
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            hCursor: LoadCursorW(null_mut(), IDC_HAND),
            lpszClassName: class,
            ..std::mem::zeroed()
        });
        let buttons_class = w!("DevicePetButtons");
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(buttons_proc),
            hInstance: instance,
            hCursor: LoadCursorW(null_mut(), IDC_HAND),
            lpszClassName: buttons_class,
            ..std::mem::zeroed()
        });
        let style = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let create = |class, title, extra| {
            CreateWindowExW(
                style | extra,
                class,
                title,
                WS_POPUP,
                0,
                0,
                1,
                1,
                null_mut(),
                null_mut(),
                instance,
                null(),
            )
        };
        let windows = Windows {
            pet: create(class, w!("Device Pet"), 0),
            panel: create(class, w!("Device Pet Panel"), WS_EX_TRANSPARENT),
            sign: create(class, w!("Device Pet Sign"), WS_EX_TRANSPARENT),
            buttons: create(buttons_class, w!("Device Pet Buttons"), 0),
        };
        let all = [windows.pet, windows.panel, windows.sign, windows.buttons];
        all.iter().all(|w| !w.is_null()).then_some(windows)
    }
}

fn spawn_reader(hwnd: HWND) {
    let hwnd = hwnd as usize;
    std::thread::spawn(move || {
        loop {
            #[cfg(debug_assertions)]
            let devices = devices::fake().or_else(devices::read);
            #[cfg(not(debug_assertions))]
            let devices = devices::read();
            if let Some(devices) = devices {
                *LATEST.lock().unwrap() = devices;
                unsafe { PostMessageW(hwnd as HWND, WM_DEVICES, 0, 0) };
            }
            std::thread::sleep(POLL);
        }
    });
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // Chỉ các message được post mới mượn APP, nên không bao giờ mượn chồng nhau.
    match message {
        WM_TIMER => with_app(App::tick),
        WM_DEVICES => with_app(App::receive_devices),
        WM_READD_TRAY => with_app(|app| {
            tray::add(app.hwnd, app.icon);
            app.tip = None;
        }),
        WM_LBUTTONDOWN => with_app(App::grab),
        WM_MOUSEMOVE => with_app(App::drag),
        WM_LBUTTONUP => with_app(App::release),
        WM_RBUTTONUP => show_menu(hwnd),
        // Bấm vào chó không được cướp focus của app đang dùng.
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        tray::CALLBACK => {
            if matches!(lparam as u32, WM_RBUTTONUP | WM_LBUTTONUP) {
                show_menu(hwnd);
            }
        }
        WM_DESTROY => {
            tray::remove(hwnd);
            unsafe { PostQuitMessage(0) };
        }
        _ => unsafe {
            // Explorer khởi động lại thì icon tray mất, cần thêm lại.
            if message == taskbar_created() {
                PostMessageW(hwnd, WM_READD_TRAY, 0, 0);
            }
            return DefWindowProcW(hwnd, message, wparam, lparam);
        },
    }
    0
}

/// Cửa sổ chứa hai nút của biển Pomodoro.
unsafe extern "system" fn buttons_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_LBUTTONUP => {
            // Tọa độ lúc bấm, không phải chỗ con trỏ đang ở khi message tới lượt.
            let (x, y) = (lparam as i16 as i32, (lparam >> 16) as i16 as i32);
            with_app(|app| app.click_sign(x, y));
        }
        WM_MOUSEMOVE => with_app(App::update_sign),
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        _ => return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
    0
}

fn show_menu(hwnd: HWND) {
    let mut active = false;
    with_app(|app| active = app.pomodoro.active());
    match tray::show_menu(hwnd, active) {
        Some(tray::Command::StartFocus) => {
            with_app(|app| app.pomodoro.start(SystemTime::now()));
        }
        Some(tray::Command::StopPomodoro) => with_app(|app| app.pomodoro.stop()),
        Some(tray::Command::OpenSettings) => {
            let mut current = None;
            with_app(|app| current = Some((app.pomodoro.settings, app.screen.dpi)));
            if let Some((current, dpi)) = current {
                settings::open(current, dpi);
            }
        }
        None => {}
    }
}

/// Cửa sổ cài đặt gọi hàm này sau khi đã lưu.
fn apply_settings(settings: Settings) {
    with_app(|app| app.pomodoro.settings = settings);
}

/// Độ dài một phút Pomodoro. Bản debug rút ngắn được, ví dụ `DEVICE_PET_MINUTE_MS=1000`.
fn minute() -> Duration {
    #[cfg(debug_assertions)]
    if let Some(ms) = std::env::var("DEVICE_PET_MINUTE_MS")
        .ok()
        .and_then(|v| v.parse().ok())
    {
        return Duration::from_millis(ms);
    }
    Duration::from_secs(60)
}

fn taskbar_created() -> u32 {
    static ID: OnceLock<u32> = OnceLock::new();
    *ID.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) })
}

fn with_app(f: impl FnOnce(&mut App)) {
    APP.with(|app| {
        if let Ok(mut app) = app.try_borrow_mut()
            && let Some(app) = app.as_mut()
        {
            f(app);
        }
    });
}

impl App {
    fn new(windows: Windows) -> Option<Self> {
        let screen = Screen::read();
        let size = cell_size(screen.dpi);
        let icon_size = unsafe { GetSystemMetricsForDpi(SM_CXSMICON, screen.dpi) };
        let seed = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_or(1, |d| d.subsec_nanos());
        let middle = (screen.work.left + screen.work.right - size) as f32 / 2.0;
        let now = Instant::now();
        Some(App {
            hwnd: windows.pet,
            panel_hwnd: windows.panel,
            sign_hwnd: windows.sign,
            buttons_hwnd: windows.buttons,
            screen,
            sheet: Sheet::load(size as usize),
            surface: Surface::new(size, size)?,
            icon: surface::create_icon(&sprite::icon(icon_size as usize), icon_size),
            pet: Pet::new(middle, seed),
            devices: Vec::new(),
            first_read: true,
            alerts: status::Alerts::default(),
            panel_visible: false,
            pomodoro: Pomodoro::new(settings::load(), minute()),
            timer: None,
            tip: None,
            sign: None,
            sign_at: (0, 0),
            sign_size: (0, 0),
            buttons: [unsafe { std::mem::zeroed() }; 2],
            grip: (0, 0),
            drawn: None,
            last_tick: now,
            last_screen_check: now,
            interval: 100,
        })
    }

    fn receive_devices(&mut self) {
        let devices = LATEST.lock().unwrap().clone();
        if !self.first_read && status::newly_connected(&self.devices, &devices) {
            self.pet.celebrate();
        }
        self.first_read = false;
        let due = self.alerts.check(&devices, self.pomodoro.focusing());
        if !due.is_empty() {
            tray::notify_low(self.hwnd, &due);
        }
        if self.devices != devices {
            self.devices = devices;
            if self.panel_visible {
                self.show_panel();
            }
        }
    }

    fn tick(&mut self) {
        let now = Instant::now();
        // Máy vừa thức dậy: không để chó nhảy một quãng dài.
        let elapsed = (now - self.last_tick).as_millis().min(250) as u32;
        self.last_tick = now;
        if now - self.last_screen_check >= SCREEN_CHECK {
            self.last_screen_check = now;
            self.check_screen();
        }
        self.tick_pomodoro();
        // Mất chuột giữa chừng (Ctrl+Alt+Del, app khác giành) thì coi như đã thả.
        if self.pet.held() && unsafe { GetCapture() } != self.hwnd {
            self.pet.release();
        }
        if self.screen.fullscreen {
            return self.set_interval(500);
        }

        let hovered = !self.pet.airborne() && self.hovered();
        let world = World {
            min_x: self.screen.work.left as f32,
            max_x: (self.screen.work.right - self.surface.width) as f32,
            speed: SPEED * self.screen.dpi as f32 / 96.0,
            mood: status::mood(&self.devices),
            still: hovered || self.pomodoro.focusing() || self.pomodoro.asking(),
        };
        self.pet.update(elapsed, &world);
        self.draw();
        // Biển đang chờ trả lời thì không để bảng che mất.
        if !hovered || self.pomodoro.asking() {
            self.hide_panel();
        } else {
            let timer = self.pomodoro.line(SystemTime::now());
            if !self.panel_visible || self.timer != timer {
                self.timer = timer;
                self.show_panel();
            }
        }
        self.update_sign();
        self.set_interval(if self.pet.airborne() {
            15
        } else if self.pet.action == Action::Run {
            30
        } else {
            100
        });
    }

    fn tick_pomodoro(&mut self) {
        let now = SystemTime::now();
        if self.pomodoro.tick(now)
            && let Some(question) = self.pomodoro.question()
        {
            self.pet.celebrate();
            tray::notify_question(self.hwnd, &question);
        }
        let tip = self.pomodoro.tip(now);
        if self.tip != tip {
            tray::set_tip(self.hwnd, tip.as_deref());
            self.tip = tip;
        }
    }

    /// Hiện, ẩn hoặc vẽ lại biển cho khớp với câu hỏi, vị trí chó và con trỏ.
    fn update_sign(&mut self) {
        let question = match self.pomodoro.question() {
            Some(q) if !self.screen.fullscreen && !self.pet.airborne() => q,
            _ => return self.hide_sign(),
        };
        let visible = self.sign.is_some();
        let state = ShownSign {
            question,
            hovered: if visible { self.hovered_button() } else { None },
            dpi: self.screen.dpi,
            light: self.screen.light,
        };
        if self.sign.as_ref() == Some(&state) && self.sign_at == self.sign_position() {
            return;
        }
        let Some(sign) = sign::render(&state.question, state.hovered, state.dpi, state.light)
        else {
            return;
        };
        self.sign_size = (sign.body.width, sign.body.height);
        self.sign_at = self.sign_position();
        let x = self.sign_at.0 + sign.offset.0;
        let y = self.sign_at.1 + sign.offset.1;
        self.buttons = sign.areas.map(|area| RECT {
            left: area.left + x,
            top: area.top + y,
            right: area.right + x,
            bottom: area.bottom + y,
        });
        sign.body
            .present(self.sign_hwnd, self.sign_at.0, self.sign_at.1);
        sign.buttons.present(self.buttons_hwnd, x, y);
        if !visible {
            show_on_top(self.sign_hwnd);
            show_on_top(self.buttons_hwnd);
        }
        self.sign = Some(state);
    }

    fn hide_sign(&mut self) {
        if self.sign.take().is_some() {
            unsafe {
                ShowWindow(self.buttons_hwnd, SW_HIDE);
                ShowWindow(self.sign_hwnd, SW_HIDE);
            }
        }
    }

    fn sign_position(&self) -> (i32, i32) {
        self.above_pet(self.sign_size.0, self.sign_size.1)
    }

    fn hovered_button(&self) -> Option<usize> {
        let cursor = cursor()?;
        self.button_at(cursor.x, cursor.y)
    }

    fn button_at(&self, x: i32, y: i32) -> Option<usize> {
        self.buttons.iter().position(|area| {
            (area.left..area.right).contains(&x) && (area.top..area.bottom).contains(&y)
        })
    }

    /// `x`, `y` tính từ góc cửa sổ nút.
    fn click_sign(&mut self, x: i32, y: i32) {
        let origin = &self.buttons[0];
        if self.sign.is_some()
            && let Some(button) = self.button_at(origin.left + x, origin.top + y)
        {
            self.pomodoro.answer(button, SystemTime::now());
            self.update_sign();
        }
    }

    fn grab(&mut self) {
        let Some(cursor) = cursor() else { return };
        let (x, y) = self.position();
        self.grip = (cursor.x - x, cursor.y - y);
        self.pet.grab();
        self.hide_panel();
        unsafe { SetCapture(self.hwnd) };
        self.set_interval(15);
    }

    fn drag(&mut self) {
        if !self.pet.held() {
            return;
        }
        let Some(cursor) = cursor() else { return };
        let work = &self.screen.work;
        let x = (cursor.x - self.grip.0)
            .min(work.right - self.surface.width)
            .max(work.left);
        let y = (cursor.y - self.grip.1).max(work.top);
        self.pet.drag_to(x as f32, (self.ground() - y) as f32);
        self.draw();
    }

    fn release(&mut self) {
        if self.pet.held() {
            self.pet.release();
            unsafe { ReleaseCapture() };
        }
    }

    fn check_screen(&mut self) {
        let screen = Screen::read();
        if screen.fullscreen && !self.screen.fullscreen {
            self.hide_panel();
            self.hide_sign();
            unsafe { ShowWindow(self.hwnd, SW_HIDE) };
        } else if !screen.fullscreen && self.screen.fullscreen {
            show_on_top(self.hwnd);
        }
        if screen.dpi != self.screen.dpi {
            let size = cell_size(screen.dpi);
            if let Some(surface) = Surface::new(size, size) {
                self.sheet = Sheet::load(size as usize);
                self.surface = surface;
                self.drawn = None;
            }
        }
        self.screen = screen;
    }

    fn set_interval(&mut self, interval: u32) {
        if self.interval != interval {
            self.interval = interval;
            unsafe { SetTimer(self.hwnd, TIMER, interval, None) };
        }
    }

    /// Góc trên trái của ô sprite trên màn hình.
    fn position(&self) -> (i32, i32) {
        let lift = self.pet.lift.round() as i32;
        (self.pet.x.round() as i32, self.ground() - lift)
    }

    /// Cạnh trên của ô sprite khi chân chó chạm mép taskbar.
    fn ground(&self) -> i32 {
        self.screen.work.bottom - self.scaled(sprite::foot(self.pet.cell()))
    }

    /// Đổi khoảng cách trong ô 128×128 sang pixel màn hình.
    fn scaled(&self, cell_px: i32) -> i32 {
        let cell = sprite::CELL as i32;
        (cell_px * self.surface.width + cell / 2) / cell
    }

    fn hovered(&self) -> bool {
        // Để chụp bảng khi thử bản debug mà không phải giữ chuột.
        #[cfg(debug_assertions)]
        if std::env::var_os("DEVICE_PET_HOVER").is_some() {
            return true;
        }
        let Some(cursor) = cursor() else {
            return false;
        };
        let (x, y) = self.position();
        let [left, top, right, bottom] = sprite::BODY.map(|v| self.scaled(v));
        (x + left..x + right).contains(&cursor.x) && (y + top..y + bottom).contains(&cursor.y)
    }

    fn draw(&mut self) {
        let (x, y) = self.position();
        let state = (self.pet.cell(), self.pet.facing_left, x, y);
        if self.drawn == Some(state) {
            return;
        }
        let pixels = self.surface.pixels();
        pixels.copy_from_slice(self.sheet.cell(self.pet.cell()));
        if self.pet.facing_left {
            for row in pixels.chunks_exact_mut(self.sheet.size) {
                row.reverse();
            }
        }
        self.surface.present(self.hwnd, x, y);
        self.drawn = Some(state);
    }

    fn show_panel(&mut self) {
        let Some(panel) = panel::render(
            self.timer.as_ref(),
            &self.devices,
            self.screen.dpi,
            self.screen.light,
        ) else {
            return;
        };
        let (x, y) = self.above_pet(panel.width, panel.height);
        panel.present(self.panel_hwnd, x, y);
        show_on_top(self.panel_hwnd);
        self.panel_visible = true;
    }

    /// Góc trên trái cho một hình đặt ngay trên đầu chó, nằm trọn trong màn hình.
    fn above_pet(&self, width: i32, height: i32) -> (i32, i32) {
        let (pet_x, pet_y) = self.position();
        let work = &self.screen.work;
        let margin = self.scaled(12);
        let x = (pet_x + (self.surface.width - width) / 2)
            .min(work.right - width - margin)
            .max(work.left + margin);
        let y = pet_y + self.scaled(sprite::BODY[1]) - height - margin;
        (x, y.max(work.top))
    }

    fn hide_panel(&mut self) {
        if self.panel_visible {
            unsafe { ShowWindow(self.panel_hwnd, SW_HIDE) };
            self.panel_visible = false;
        }
    }
}

fn cursor() -> Option<POINT> {
    let mut point = POINT { x: 0, y: 0 };
    (unsafe { GetCursorPos(&mut point) } != 0).then_some(point)
}

fn cell_size(dpi: u32) -> i32 {
    (CELL_PX * dpi / 96) as i32
}

fn show_on_top(hwnd: HWND) {
    let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW;
    unsafe { SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, flags) };
}
