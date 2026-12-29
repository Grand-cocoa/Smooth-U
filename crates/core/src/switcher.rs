//! 切换框单独维护最近使用顺序。任务栏和全屏检测仍使用系统的窗口层级。

/// 窗口句柄可能被重用，刷新时同时核对进程编号。
#[derive(Default)]
pub struct RecentWindows(Vec<(isize, u32)>);

impl RecentWindows {
    /// 首次按系统顺序初始化。此后只移除消失的窗口、补入新窗口，最小化不会改变使用顺序。
    pub fn refresh(&mut self, windows: impl Iterator<Item = (isize, u32)>) {
        let live: Vec<_> = windows.collect();
        let mut new: std::collections::HashSet<_> = live.iter().copied().collect();
        self.0.retain(|key| new.remove(key));
        self.0.extend(live.into_iter().filter(|key| new.contains(key)));
    }

    /// 只提升可切换的窗口，任务栏、桌面及临时弹窗不占用最近使用的位置。
    pub fn activate(&mut self, hwnd: isize) {
        if let Some(i) = self.0.iter().position(|&(h, _)| h == hwnd) {
            self.0[..=i].rotate_right(1);
        }
    }

    /// 一次 Alt+Tab 使用同一份快照，按住 Alt 连续切换时顺序不跳动。
    pub fn snapshot(&self) -> Vec<isize> {
        self.0.iter().map(|&(h, _)| h).collect()
    }
}

/// Tab 和 Shift+Tab 只从键盘当前选中项前进或后退，首尾循环。
pub fn step(windows: &[isize], selected: usize, by: isize) -> Option<usize> {
    (!windows.is_empty()).then(|| (selected as isize + by).rem_euclid(windows.len() as isize) as usize)
}

/// 关闭其他窗口时保留原选择。关闭所选窗口时优先选择下一项，末项则退回上一项。
pub fn remove(windows: &mut Vec<isize>, selected: &mut usize, hwnd: isize) {
    if let Some(i) = windows.iter().position(|&h| h == hwnd) {
        windows.remove(i);
        if i < *selected {
            *selected -= 1;
        } else {
            *selected = (*selected).min(windows.len().saturating_sub(1));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minimizing_keeps_the_last_active_window_second_in_either_event_order() {
        for activation_first in [false, true] {
            let mut recent = RecentWindows::default();
            recent.refresh([(1, 10), (2, 20), (3, 30)].into_iter());
            recent.activate(1);
            if activation_first {
                recent.activate(2);
            }
            // 最小化后，系统枚举把窗口 1 放到最末尾。
            recent.refresh([(2, 20), (3, 30), (1, 10)].into_iter());
            if !activation_first {
                recent.activate(2);
            }
            recent.activate(999);
            assert_eq!(recent.snapshot(), [2, 1, 3]);
            recent.refresh([(3, 30), (1, 10), (2, 20)].into_iter());
            recent.activate(3);
            assert_eq!(recent.snapshot(), [3, 2, 1]);
        }
    }

    #[test]
    fn minimizing_a_background_window_keeps_the_foreground_first() {
        let mut recent = RecentWindows::default();
        recent.refresh([(1, 10), (2, 20), (3, 30)].into_iter());
        // 窗口 3 直接最小化，窗口 1 一直在前台，刷新后仍是首项。
        recent.activate(3);
        recent.refresh([(1, 10), (2, 20), (3, 30)].into_iter());
        recent.activate(1);
        assert_eq!(recent.snapshot(), [1, 3, 2]);
    }

    #[test]
    fn reused_handles_and_closed_windows_lose_their_history() {
        let mut recent = RecentWindows::default();
        recent.refresh([(1, 10), (2, 20), (3, 30)].into_iter());
        recent.activate(2);
        recent.refresh([(2, 40), (3, 30), (4, 50)].into_iter());
        assert_eq!(recent.snapshot(), [3, 2, 4]);
        recent.activate(4);
        assert_eq!(recent.snapshot(), [4, 3, 2]);
    }

    #[test]
    fn tab_advances_one_window_and_wraps_in_both_directions() {
        let windows = [11, 22, 33];
        let mut selected = 0;
        for (by, expected) in [(1, 22), (1, 33), (1, 11), (-1, 33), (-1, 22)] {
            selected = step(&windows, selected, by).unwrap();
            assert_eq!(windows[selected], expected);
        }
        assert_eq!(step(&[11], 0, 1), Some(0));
        assert_eq!(step(&[], 0, 1), None);
    }

    #[test]
    fn closing_a_card_keeps_selection_in_bounds() {
        let (mut windows, mut selected) = (vec![1, 2, 3, 4], 1);
        for (closed, next) in [(1, Some(2)), (2, Some(3)), (4, Some(3)), (3, None)] {
            remove(&mut windows, &mut selected, closed);
            assert_eq!(windows.get(selected).copied(), next);
        }
        assert_eq!(selected, 0);
    }
}
