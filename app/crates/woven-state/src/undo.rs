pub const KEPT: usize = 100;

pub struct History<T> {
    undo: Vec<T>,
    redo: Vec<T>,
}

impl<T> Default for History<T> {
    fn default() -> Self {
        History {
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }
}

impl<T> History<T> {
    pub fn keep(&mut self, entry: T) {
        self.redo.clear();
        self.undo.push(entry);
        if self.undo.len() > KEPT {
            self.undo.remove(0);
        }
    }

    pub fn last(&self, undoing: bool) -> Option<&T> {
        self.stack(undoing).last()
    }

    pub fn pop(&mut self, undoing: bool) -> Option<T> {
        self.stack_mut(undoing).pop()
    }

    pub fn push_inverse(&mut self, undoing: bool, inverse: T) {
        self.stack_mut(!undoing).push(inverse);
    }

    pub fn undos(&self) -> &[T] {
        &self.undo
    }

    pub fn redos(&self) -> &[T] {
        &self.redo
    }

    pub fn retain_undos(&mut self, keep: impl FnMut(&T) -> bool) {
        self.undo.retain(keep);
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut T> {
        self.undo.iter_mut().chain(&mut self.redo)
    }

    fn stack(&self, undoing: bool) -> &Vec<T> {
        match undoing {
            true => &self.undo,
            false => &self.redo,
        }
    }

    fn stack_mut(&mut self, undoing: bool) -> &mut Vec<T> {
        match undoing {
            true => &mut self.undo,
            false => &mut self.redo,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{History, KEPT};

    #[test]
    fn a_step_moves_its_inverse_to_the_other_stack() {
        let mut history = History::default();
        history.keep(1);
        history.keep(2);
        assert_eq!(history.last(true), Some(&2));
        assert_eq!(history.last(false), None);

        let undone = history.pop(true).unwrap();
        history.push_inverse(true, -undone);
        assert_eq!(
            (history.last(true), history.last(false)),
            (Some(&1), Some(&-2))
        );

        let redone = history.pop(false).unwrap();
        history.push_inverse(false, -redone);
        assert_eq!((history.last(true), history.last(false)), (Some(&2), None));
    }

    #[test]
    fn a_new_edit_forgets_what_could_be_redone() {
        let mut history = History::default();
        history.keep(1);
        let undone = history.pop(true).unwrap();
        history.push_inverse(true, undone);
        assert_eq!(history.last(false), Some(&1));
        history.keep(3);
        assert_eq!(history.last(false), None);
    }

    #[test]
    fn only_the_last_hundred_edits_are_kept() {
        let mut history = History::default();
        (0..KEPT + 5).for_each(|edit| history.keep(edit));
        assert_eq!(history.undos().len(), KEPT);
        assert_eq!(history.undos().first(), Some(&5));
        assert_eq!(history.last(true), Some(&(KEPT + 4)));
    }

    #[test]
    fn edits_can_be_dropped_and_rewritten_in_place() {
        let mut history = History::default();
        [1, 2, 3].into_iter().for_each(|edit| history.keep(edit));
        let undone = history.pop(true).unwrap();
        history.push_inverse(true, undone);
        history.retain_undos(|&edit| edit != 1);
        history.iter_mut().for_each(|edit| *edit *= 10);
        assert_eq!(history.undos(), [20]);
        assert_eq!(history.last(false), Some(&30));
    }
}
