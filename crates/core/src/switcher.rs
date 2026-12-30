//! Alt+Tab 使用上游与多桌面共用的最近使用顺序，额外处理窗口句柄复用和键盘步进。

/// 其他虚拟桌面的窗口可能暂时不在列表中，只在同一窗口句柄明确换了进程时移除历史。
pub fn forget_reused(recent: &mut Vec<isize>, before: impl Iterator<Item = (isize, u32)>, now: impl Iterator<Item = (isize, u32)>) {
    if recent.is_empty() {
        return;
    }
    let old: std::collections::HashMap<_, _> = before.collect();
    for (h, pid) in now {
        if old.get(&h).is_some_and(|&prev| prev != pid) {
            recent.retain(|&window| window != h);
        }
    }
}

/// Tab 和 Shift+Tab 只从键盘当前选中项前进或后退，首尾循环。
pub fn step(windows: &[isize], selected: usize, by: isize) -> Option<usize> {
    (!windows.is_empty()).then(|| (selected as isize + by).rem_euclid(windows.len() as isize) as usize)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tasks::{begin, by_use, leave, used};

    #[test]
    fn minimizing_keeps_the_last_active_window_second_in_either_event_order() {
        for activation_first in [false, true] {
            let mut recent = vec![1, 2, 3];
            if activation_first {
                used(&mut recent, 2);
            }
            // 收到最小化通知，刷新列表时重新确认真实前台。
            used(&mut recent, 1);
            used(&mut recent, 2);
            let list = by_use(&[2, 3, 1], &recent);
            assert_eq!(list, [2, 1, 3]);
            assert_eq!(begin(&list, &recent, false, false), 1);
            used(&mut recent, 3);
            assert_eq!(by_use(&[3, 1, 2], &recent), [3, 2, 1]);
        }
    }

    #[test]
    fn minimizing_a_background_window_keeps_the_foreground_first() {
        let mut recent = vec![1, 2, 3];
        used(&mut recent, 3);
        used(&mut recent, 1);
        assert_eq!(by_use(&[1, 2, 3], &recent), [1, 3, 2]);
    }

    #[test]
    fn reused_handles_and_closed_windows_lose_their_history() {
        let mut recent = vec![2, 3, 1];
        forget_reused(&mut recent, [(1, 10), (2, 20), (3, 30)].into_iter(), [(2, 40), (3, 30), (4, 50)].into_iter());
        assert_eq!(by_use(&[2, 3, 4], &recent), [3, 2, 4]);
        // 句柄 1 可能在其他桌面，回到该桌面时仍保留顺序。
        assert_eq!(recent, [3, 1]);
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
            selected = leave(&mut windows, selected, closed);
            assert_eq!(windows.get(selected).copied(), next);
        }
        assert_eq!(selected, 0);
    }
}
