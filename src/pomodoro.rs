//! Luật Pomodoro: các pha, câu hỏi khi hết giờ và các con số cài đặt.
//! Logic thuần, không gọi Windows.

use std::time::{Duration, SystemTime};

/// Số phút thêm vào khi bấm "+5 phút" hoặc "Nghỉ thêm 5 phút".
const EXTRA_MIN: u32 = 5;

pub struct Field {
    key: &'static str,
    pub label: &'static str,
    pub unit: &'static str,
    pub min: u32,
    pub max: u32,
    pub default: u32,
}

const FOCUS: usize = 0;
const SHORT_BREAK: usize = 1;
const LONG_BREAK: usize = 2;
const SESSIONS: usize = 3;

pub const FIELDS: [Field; 4] = [
    Field {
        key: "focus_min",
        label: "Tập trung",
        unit: "phút",
        min: 1,
        max: 180,
        default: 25,
    },
    Field {
        key: "short_break_min",
        label: "Nghỉ ngắn",
        unit: "phút",
        min: 1,
        max: 60,
        default: 5,
    },
    Field {
        key: "long_break_min",
        label: "Nghỉ dài",
        unit: "phút",
        min: 1,
        max: 120,
        default: 15,
    },
    Field {
        key: "sessions_before_long",
        label: "Nghỉ dài sau mỗi",
        unit: "phiên",
        min: 1,
        max: 10,
        default: 4,
    },
];

impl Field {
    /// Đọc số người dùng nhập, `None` nếu không phải số hoặc ngoài giới hạn.
    pub fn parse(&self, text: &str) -> Option<u32> {
        let value = text.trim().parse().ok()?;
        (self.min..=self.max).contains(&value).then_some(value)
    }
}

/// Giá trị theo thứ tự của `FIELDS`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings(pub [u32; FIELDS.len()]);

impl Default for Settings {
    fn default() -> Self {
        Settings(FIELDS.map(|f| f.default))
    }
}

impl Settings {
    /// Dòng thiếu, hỏng hoặc ngoài giới hạn thì khóa đó dùng mặc định.
    pub fn from_text(text: &str) -> Self {
        let mut settings = Settings::default();
        for line in text.trim_start_matches('\u{feff}').lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            if let Some(i) = FIELDS.iter().position(|f| f.key == key.trim())
                && let Some(value) = FIELDS[i].parse(value)
            {
                settings.0[i] = value;
            }
        }
        settings
    }

    pub fn to_text(self) -> String {
        FIELDS
            .iter()
            .zip(self.0)
            .map(|(field, value)| format!("{}={value}\n", field.key))
            .collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Focus,
    Break,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Stopped,
    /// Mốc kết thúc theo giờ hệ thống, nên lúc máy ngủ vẫn được tính.
    Running(Phase, SystemTime),
    /// Hết giờ, chờ người dùng chọn.
    Asking(Phase),
}

/// Nội dung biển khi hết một quãng.
#[derive(Clone, Debug, PartialEq)]
pub struct Question {
    pub done: String,
    pub ask: &'static str,
    /// Nút chính, rồi nút thêm giờ.
    pub buttons: [String; 2],
}

pub struct Pomodoro {
    /// Đổi lúc nào cũng được, chỉ áp dụng từ quãng sau.
    pub settings: Settings,
    /// Độ dài một phút, bản debug rút ngắn được để thử.
    minute: Duration,
    state: State,
    /// Tổng số phút của phiên đang làm, tính cả các lần thêm giờ.
    focus_min: u32,
    /// Số phiên đã xong kể từ lần nghỉ dài trước.
    sessions: u32,
}

impl Pomodoro {
    pub fn new(settings: Settings, minute: Duration) -> Self {
        Pomodoro {
            settings,
            minute,
            state: State::Stopped,
            focus_min: 0,
            sessions: 0,
        }
    }

    pub fn active(&self) -> bool {
        self.state != State::Stopped
    }

    pub fn focusing(&self) -> bool {
        matches!(self.state, State::Running(Phase::Focus, _))
    }

    pub fn asking(&self) -> bool {
        matches!(self.state, State::Asking(_))
    }

    pub fn start(&mut self, now: SystemTime) {
        if !self.active() {
            self.start_focus(now);
        }
    }

    pub fn stop(&mut self) {
        self.state = State::Stopped;
        self.sessions = 0;
    }

    /// Trả về `true` đúng một lần khi quãng đang chạy vừa hết.
    pub fn tick(&mut self, now: SystemTime) -> bool {
        match self.state {
            State::Running(phase, end) if now >= end => {
                self.state = State::Asking(phase);
                true
            }
            _ => false,
        }
    }

    /// Bấm nút trên biển, theo thứ tự trong `Question::buttons`.
    pub fn answer(&mut self, button: usize, now: SystemTime) {
        match (self.state, button) {
            (State::Asking(Phase::Focus), 0) => {
                let minutes = self.next_break();
                self.sessions = if self.long_break_due() {
                    0
                } else {
                    self.sessions + 1
                };
                self.run(Phase::Break, minutes, now);
            }
            (State::Asking(Phase::Break), 0) => self.start_focus(now),
            (State::Asking(phase), _) => {
                if phase == Phase::Focus {
                    self.focus_min += EXTRA_MIN;
                }
                self.run(phase, EXTRA_MIN, now);
            }
            _ => {}
        }
    }

    pub fn question(&self) -> Option<Question> {
        match self.state {
            State::Asking(Phase::Focus) => Some(Question {
                done: format!("Xong {} phút!", self.focus_min),
                ask: "Nghỉ chưa?",
                buttons: [
                    format!("Nghỉ {} phút", self.next_break()),
                    format!("+{EXTRA_MIN} phút"),
                ],
            }),
            State::Asking(Phase::Break) => Some(Question {
                done: "Hết giờ nghỉ!".into(),
                ask: "Làm tiếp chưa?",
                buttons: ["Bắt đầu".into(), format!("Nghỉ thêm {EXTRA_MIN} phút")],
            }),
            _ => None,
        }
    }

    /// Dòng đầu của bảng khi hover: tên quãng và thời gian còn lại.
    pub fn line(&self, now: SystemTime) -> Option<(&'static str, String)> {
        let (name, left) = self.remaining(now)?;
        let seconds = left.as_millis().div_ceil(1000);
        Some((name, format!("còn {:02}:{:02}", seconds / 60, seconds % 60)))
    }

    /// Chữ cho icon tray, `None` khi không chạy.
    pub fn tip(&self, now: SystemTime) -> Option<String> {
        if let Some(question) = self.question() {
            return Some(format!("{} {}", question.done, question.ask));
        }
        let (name, left) = self.remaining(now)?;
        let minutes = left.as_millis().div_ceil(60_000);
        Some(format!("{name} · còn {minutes} phút"))
    }

    fn remaining(&self, now: SystemTime) -> Option<(&'static str, Duration)> {
        let State::Running(phase, end) = self.state else {
            return None;
        };
        let name = match phase {
            Phase::Focus => "Tập trung",
            Phase::Break => "Nghỉ",
        };
        Some((name, end.duration_since(now).unwrap_or_default()))
    }

    fn start_focus(&mut self, now: SystemTime) {
        self.focus_min = self.settings.0[FOCUS];
        self.run(Phase::Focus, self.focus_min, now);
    }

    fn run(&mut self, phase: Phase, minutes: u32, now: SystemTime) {
        self.state = State::Running(phase, now + self.minute * minutes);
    }

    fn long_break_due(&self) -> bool {
        self.sessions + 1 >= self.settings.0[SESSIONS]
    }

    fn next_break(&self) -> u32 {
        let kind = if self.long_break_due() {
            LONG_BREAK
        } else {
            SHORT_BREAK
        };
        self.settings.0[kind]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINUTE: Duration = Duration::from_secs(60);

    fn at(minutes: u32) -> SystemTime {
        SystemTime::UNIX_EPOCH + MINUTE * minutes
    }

    fn started() -> Pomodoro {
        let mut pomodoro = Pomodoro::new(Settings::default(), MINUTE);
        pomodoro.start(at(0));
        pomodoro
    }

    fn buttons(pomodoro: &Pomodoro) -> [String; 2] {
        pomodoro.question().unwrap().buttons
    }

    #[test]
    fn asks_once_and_waits_forever_for_an_answer() {
        let mut pomodoro = started();
        assert!(pomodoro.focusing());
        assert!(!pomodoro.tick(at(24)));
        assert!(pomodoro.tick(at(25)));
        assert!(!pomodoro.tick(at(9999)));
        assert!(pomodoro.asking() && !pomodoro.focusing());
        assert_eq!(pomodoro.question().unwrap().done, "Xong 25 phút!");
        assert_eq!(buttons(&pomodoro), ["Nghỉ 5 phút", "+5 phút"]);

        pomodoro.answer(0, at(9999));
        assert!(!pomodoro.tick(at(10_003)));
        assert!(pomodoro.tick(at(10_004)));
        assert_eq!(buttons(&pomodoro), ["Bắt đầu", "Nghỉ thêm 5 phút"]);

        pomodoro.answer(0, at(10_010));
        assert!(pomodoro.focusing());
        assert!(!pomodoro.tick(at(10_034)));
        assert!(pomodoro.tick(at(10_035)));
    }

    #[test]
    fn extra_time_can_repeat_and_adds_up() {
        let mut pomodoro = started();
        pomodoro.tick(at(25));
        pomodoro.answer(1, at(25));
        assert!(pomodoro.focusing());
        assert!(pomodoro.tick(at(30)));
        pomodoro.answer(1, at(30));
        assert!(pomodoro.tick(at(35)));
        assert_eq!(pomodoro.question().unwrap().done, "Xong 35 phút!");

        pomodoro.answer(0, at(35));
        pomodoro.tick(at(40));
        pomodoro.answer(1, at(40));
        assert!(!pomodoro.focusing());
        assert!(!pomodoro.tick(at(44)));
        assert!(pomodoro.tick(at(45)));
    }

    /// Làm trọn một phiên rồi nghỉ, trả về chữ trên nút nghỉ.
    fn finish_session(pomodoro: &mut Pomodoro, now: &mut u32) -> String {
        *now += 1000;
        assert!(pomodoro.tick(at(*now)));
        let label = buttons(pomodoro)[0].clone();
        pomodoro.answer(0, at(*now));
        *now += 1000;
        assert!(pomodoro.tick(at(*now)));
        pomodoro.answer(0, at(*now));
        label
    }

    #[test]
    fn every_fourth_break_is_long_until_stopped() {
        let mut pomodoro = started();
        let mut now = 0;
        let labels: Vec<_> = (0..8)
            .map(|_| finish_session(&mut pomodoro, &mut now))
            .collect();
        let long: Vec<_> = labels.iter().map(|l| l == "Nghỉ 15 phút").collect();
        assert_eq!(
            long,
            [false, false, false, true, false, false, false, true]
        );

        for _ in 0..3 {
            finish_session(&mut pomodoro, &mut now);
        }
        pomodoro.stop();
        assert!(!pomodoro.active() && pomodoro.question().is_none());
        pomodoro.start(at(now));
        assert_eq!(finish_session(&mut pomodoro, &mut now), "Nghỉ 5 phút");
    }

    #[test]
    fn new_settings_apply_from_the_next_stretch() {
        let mut pomodoro = started();
        pomodoro.settings = Settings([50, 10, 20, 4]);
        assert!(pomodoro.tick(at(25)));
        assert_eq!(pomodoro.question().unwrap().done, "Xong 25 phút!");
        pomodoro.answer(0, at(25));
        assert!(!pomodoro.tick(at(34)));
        assert!(pomodoro.tick(at(35)));
        pomodoro.answer(0, at(35));
        assert!(!pomodoro.tick(at(84)));
        assert!(pomodoro.tick(at(85)));
    }

    #[test]
    fn answers_and_starts_at_the_wrong_time_do_nothing() {
        let mut pomodoro = Pomodoro::new(Settings::default(), MINUTE);
        pomodoro.answer(0, at(0));
        assert!(!pomodoro.active() && !pomodoro.tick(at(100)));
        pomodoro.start(at(0));
        pomodoro.start(at(20));
        pomodoro.answer(0, at(20));
        assert!(pomodoro.tick(at(25)));
    }

    #[test]
    fn shows_time_left() {
        let mut pomodoro = started();
        let now = at(12) + Duration::from_millis(25_500);
        assert_eq!(
            pomodoro.line(now),
            Some(("Tập trung", "còn 12:35".to_string()))
        );
        assert_eq!(pomodoro.tip(now).unwrap(), "Tập trung · còn 13 phút");
        pomodoro.tick(at(25));
        assert_eq!(pomodoro.line(at(25)), None);
        assert_eq!(pomodoro.tip(at(25)).unwrap(), "Xong 25 phút! Nghỉ chưa?");
        pomodoro.stop();
        assert_eq!(pomodoro.tip(at(25)), None);
    }

    #[test]
    fn settings_survive_a_round_trip_and_bad_files() {
        let settings = Settings([50, 10, 30, 2]);
        assert_eq!(Settings::from_text(&settings.to_text()), settings);
        assert_eq!(Settings::from_text(""), Settings::default());
        assert_eq!(
            Settings::from_text(
                "\u{feff}focus_min = 40\r\nshort_break_min=0\nlong_break_min=abc\nrác\nlạ=3\nsessions_before_long=11"
            ),
            Settings([40, 5, 15, 4])
        );
    }
}
