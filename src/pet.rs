//! Hành vi và hoạt ảnh của chó. Logic thuần, không gọi Windows.

use crate::status::Mood;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Idle,
    Run,
    Happy,
    Sad,
    Down,
    /// Đang bị nhấc lên hoặc đang rơi: dùng khung chạy nên chân quẫy trên không.
    Airborne,
}

impl Action {
    /// Khung đầu trong sheet (đếm theo ô, 4 ô mỗi hàng) và số khung.
    fn frames(self) -> (usize, usize) {
        match self {
            Action::Idle => (0, 6),
            Action::Happy => (8, 7),
            Action::Run | Action::Airborne => (16, 6),
            Action::Sad => (24, 10),
            Action::Down => (36, 8),
        }
    }

    /// Khung quay lại sau khi chạy hết. Nằm xuống chỉ diễn một lần, rồi lặp tư thế nằm.
    fn loop_start(self) -> usize {
        if self == Action::Down { 4 } else { 0 }
    }

    fn frame_ms(self, step: usize) -> u32 {
        match self {
            // Hai khung đầu là nhắm mắt: chớp nhanh rồi mở mắt lâu.
            Action::Idle if step == 5 => 2200,
            Action::Idle => 110,
            Action::Run | Action::Airborne => 90,
            Action::Happy => 130,
            Action::Sad if step == 9 => 1200,
            Action::Sad => 180,
            Action::Down => 260,
        }
    }
}

pub struct World {
    pub min_x: f32,
    pub max_x: f32,
    /// Tốc độ chạy, pixel mỗi giây, đã nhân DPI.
    pub speed: f32,
    pub mood: Mood,
    /// Phải đứng yên: đang được hover, đang trong giờ tập trung hoặc đang giơ biển.
    pub still: bool,
}

/// Gia tốc rơi, tính theo tốc độ chạy để tự nhân DPI.
const GRAVITY_PER_SPEED: f32 = 25.0;

pub struct Pet {
    pub x: f32,
    /// Độ cao của chân so với mép taskbar.
    pub lift: f32,
    fall_speed: f32,
    held: bool,
    pub facing_left: bool,
    pub action: Action,
    step: usize,
    step_ms: u32,
    target: f32,
    rest_ms: u32,
    celebrate: bool,
    rng: u32,
}

impl Pet {
    pub fn new(x: f32, seed: u32) -> Self {
        Pet {
            x,
            lift: 0.0,
            fall_speed: 0.0,
            held: false,
            facing_left: false,
            action: Action::Idle,
            step: 0,
            step_ms: 0,
            target: x,
            rest_ms: 2000,
            celebrate: false,
            rng: seed | 1,
        }
    }

    pub fn celebrate(&mut self) {
        self.celebrate = true;
    }

    pub fn held(&self) -> bool {
        self.held
    }

    pub fn airborne(&self) -> bool {
        self.held || self.lift > 0.0
    }

    pub fn grab(&mut self) {
        self.held = true;
        self.fall_speed = 0.0;
    }

    /// Đưa chó tới chỗ con trỏ khi đang kéo.
    pub fn drag_to(&mut self, x: f32, lift: f32) {
        if self.held {
            self.x = x;
            self.lift = lift.max(0.0);
        }
    }

    /// Thả chó ra, chó rơi xuống mép taskbar.
    pub fn release(&mut self) {
        self.held = false;
    }

    /// Chỉ số ô trong sheet.
    pub fn cell(&self) -> usize {
        self.action.frames().0 + self.step
    }

    pub fn update(&mut self, dt_ms: u32, world: &World) {
        self.x = self.x.clamp(world.min_x, world.max_x);
        let finished_loop = self.animate(dt_ms);
        let celebrate = std::mem::take(&mut self.celebrate);
        if !self.held && self.lift > 0.0 {
            self.fall(dt_ms, world);
        }

        match world.mood {
            Mood::Critical => return self.set(Action::Down),
            Mood::Low => return self.set(Action::Sad),
            Mood::Normal => {}
        }
        if self.airborne() {
            return self.set(Action::Airborne);
        }
        if celebrate {
            return self.set(Action::Happy);
        }
        match self.action {
            Action::Happy if !finished_loop => {}
            Action::Happy | Action::Sad | Action::Down | Action::Airborne => self.rest(),
            Action::Run if world.still => self.rest(),
            Action::Run => self.run(dt_ms, world),
            Action::Idle if world.still => {}
            Action::Idle => {
                self.rest_ms = self.rest_ms.saturating_sub(dt_ms);
                if self.rest_ms == 0 {
                    self.target = world.min_x + self.random() * (world.max_x - world.min_x);
                    self.facing_left = self.target < self.x;
                    self.set(Action::Run);
                }
            }
        }
    }

    fn fall(&mut self, dt_ms: u32, world: &World) {
        let seconds = dt_ms as f32 / 1000.0;
        self.fall_speed += world.speed * GRAVITY_PER_SPEED * seconds;
        self.lift = (self.lift - self.fall_speed * seconds).max(0.0);
    }

    fn run(&mut self, dt_ms: u32, world: &World) {
        self.target = self.target.clamp(world.min_x, world.max_x);
        let distance = self.target - self.x;
        let stride = world.speed * dt_ms as f32 / 1000.0;
        if distance.abs() <= stride {
            self.x = self.target;
            self.rest();
        } else {
            self.x += stride.copysign(distance);
            self.facing_left = distance < 0.0;
        }
    }

    fn rest(&mut self) {
        self.rest_ms = 3000 + (self.random() * 7000.0) as u32;
        self.set(Action::Idle);
    }

    fn set(&mut self, action: Action) {
        if self.action != action {
            self.action = action;
            self.step = 0;
            self.step_ms = 0;
        }
    }

    /// Trả về `true` khi vừa diễn xong khung cuối.
    fn animate(&mut self, dt_ms: u32) -> bool {
        let count = self.action.frames().1;
        let mut finished = false;
        self.step_ms += dt_ms;
        while self.step_ms >= self.action.frame_ms(self.step) {
            self.step_ms -= self.action.frame_ms(self.step);
            self.step += 1;
            if self.step == count {
                self.step = self.action.loop_start();
                finished = true;
            }
        }
        finished
    }

    /// Xorshift, trả về số trong [0, 1).
    fn random(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng >> 8) as f32 / (1u32 << 24) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world(mood: Mood, still: bool) -> World {
        World {
            min_x: 0.0,
            max_x: 500.0,
            speed: 100.0,
            mood,
            still,
        }
    }

    fn step_until(pet: &mut Pet, world: &World, action: Action) -> bool {
        (0..2000).any(|_| {
            pet.update(50, world);
            pet.action == action
        })
    }

    #[test]
    fn wanders_inside_bounds_and_faces_where_it_runs() {
        let mut pet = Pet::new(250.0, 7);
        let world = world(Mood::Normal, false);
        let (mut left, mut right) = (false, false);
        for _ in 0..20_000 {
            let before = pet.x;
            pet.update(50, &world);
            assert!((0.0..=500.0).contains(&pet.x));
            if pet.action == Action::Run && pet.x != before {
                assert_eq!(pet.facing_left, pet.x < before);
                left |= pet.facing_left;
                right |= !pet.facing_left;
            }
        }
        assert!(left && right);
    }

    #[test]
    fn keeps_still_until_allowed_to_run_again() {
        let mut pet = Pet::new(250.0, 7);
        assert!(step_until(
            &mut pet,
            &world(Mood::Normal, false),
            Action::Run
        ));
        pet.update(50, &world(Mood::Normal, true));
        let x = pet.x;
        assert!(!step_until(
            &mut pet,
            &world(Mood::Normal, true),
            Action::Run
        ));
        assert_eq!(pet.x, x);
        assert!(step_until(
            &mut pet,
            &world(Mood::Normal, false),
            Action::Run
        ));
    }

    #[test]
    fn low_battery_moods_override_everything_then_recover() {
        let mut pet = Pet::new(250.0, 7);
        pet.celebrate();
        pet.update(50, &world(Mood::Low, true));
        assert_eq!(pet.action, Action::Sad);
        pet.update(50, &world(Mood::Critical, false));
        assert_eq!(pet.action, Action::Down);
        pet.update(50, &world(Mood::Normal, false));
        assert_eq!(pet.action, Action::Idle);
    }

    #[test]
    fn collapse_plays_once_then_stays_on_last_row() {
        let mut pet = Pet::new(0.0, 7);
        let world = world(Mood::Critical, false);
        let cells: Vec<usize> = (0..200)
            .map(|_| {
                pet.update(50, &world);
                pet.cell()
            })
            .collect();
        assert_eq!(cells[0], 36);
        assert!(cells[60..].iter().all(|c| (40..44).contains(c)));
    }

    #[test]
    fn dragged_pet_stays_put_until_released_then_falls_and_rests() {
        let mut pet = Pet::new(0.0, 7);
        let world = world(Mood::Normal, false);
        pet.grab();
        pet.drag_to(300.0, 200.0);
        for _ in 0..100 {
            pet.update(50, &world);
        }
        assert_eq!((pet.x, pet.lift, pet.action), (300.0, 200.0, Action::Airborne));

        pet.release();
        let mut previous = pet.lift;
        while pet.lift > 0.0 {
            pet.update(16, &world);
            assert!(pet.lift < previous);
            previous = pet.lift;
        }
        pet.update(16, &world);
        assert_eq!((pet.x, pet.action), (300.0, Action::Idle));
    }

    #[test]
    fn drag_is_ignored_unless_held_and_never_goes_below_ground() {
        let mut pet = Pet::new(0.0, 7);
        pet.drag_to(300.0, 200.0);
        assert_eq!((pet.x, pet.lift), (0.0, 0.0));
        pet.grab();
        pet.drag_to(300.0, -50.0);
        assert_eq!(pet.lift, 0.0);
    }

    #[test]
    fn exhausted_pet_keeps_its_pose_while_dragged_and_still_falls() {
        let mut pet = Pet::new(0.0, 7);
        let world = world(Mood::Critical, false);
        pet.grab();
        pet.drag_to(10.0, 100.0);
        pet.update(50, &world);
        assert_eq!(pet.action, Action::Down);
        pet.release();
        for _ in 0..40 {
            pet.update(50, &world);
        }
        assert_eq!((pet.lift, pet.action), (0.0, Action::Down));
    }

    #[test]
    fn celebration_plays_once() {
        let mut pet = Pet::new(0.0, 7);
        let world = world(Mood::Normal, false);
        pet.celebrate();
        pet.update(50, &world);
        assert_eq!(pet.action, Action::Happy);
        assert!(step_until(&mut pet, &world, Action::Idle));
    }
}
