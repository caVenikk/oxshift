/// Fractional history position relative to the emulator's integer-row viewport.
#[derive(Default)]
pub(crate) struct HistoryScroll {
    position: Option<f64>,
    model: usize,
}

impl HistoryScroll {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn synchronize(&mut self, model: usize, history: usize, alternate: bool) {
        if alternate || model == 0 || self.position.is_some_and(|_| self.model != model) {
            self.reset();
        }
        if let Some(position) = &mut self.position {
            *position = position.min(history as f64);
        }
    }

    /// Returns the integer rows the emulator must move; the rest is painted.
    pub fn push(&mut self, pixels: f32, line_height: f32, model: usize, history: usize) -> i32 {
        if line_height <= 0. || !pixels.is_finite() {
            return 0;
        }
        let previous = self.position.unwrap_or(model as f64);
        let mut next = (previous + pixels as f64 / line_height as f64).clamp(0., history as f64);
        if (next - next.round()).abs() < 0.00001 {
            next = next.round();
        }
        let integer = next.ceil() as usize;
        let before = if self.position.is_some() {
            self.model
        } else {
            model
        };
        self.position = Some(next);
        self.model = integer;
        integer as i32 - before as i32
    }

    pub fn translation(&self, line_height: f32) -> f32 {
        self.position.map_or(0., |position| {
            ((position - self.model as f64) * line_height as f64) as f32
        })
    }

    pub fn position(&self, model: usize) -> f32 {
        self.position.unwrap_or(model as f64) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fractional_rows_move_continuously_and_land_exactly() {
        let mut scroll = HistoryScroll::default();
        assert_eq!(scroll.push(5., 20., 0, 100), 1);
        assert_eq!(scroll.translation(20.), -15.);
        assert_eq!(scroll.position(1), 0.25);
        scroll.synchronize(1, 100, false);
        assert_eq!(scroll.push(15., 20., 1, 100), 0);
        assert_eq!(scroll.translation(20.), 0.);
        assert_eq!(scroll.position(1), 1.);
        assert_eq!(scroll.push(-5., 20., 1, 100), 0);
        assert_eq!(scroll.translation(20.), -5.);
        assert_eq!(scroll.push(-15., 20., 1, 100), -1);
        assert_eq!(scroll.translation(20.), 0.);
    }

    #[test]
    fn boundaries_and_programmatic_screen_changes_clear_fraction() {
        let mut scroll = HistoryScroll::default();
        assert_eq!(scroll.push(10000., 20., 0, 3), 3);
        assert_eq!(scroll.position(3), 3.);
        scroll.push(-5., 20., 3, 3);
        scroll.synchronize(0, 3, false);
        assert_eq!(scroll.translation(20.), 0.);
        scroll.push(5., 20., 0, 3);
        scroll.synchronize(1, 3, true);
        assert_eq!(scroll.translation(20.), 0.);
        scroll.push(5., 20., 1, 3);
        scroll.synchronize(3, 3, false);
        assert_eq!(scroll.translation(20.), 0.);
    }
}
