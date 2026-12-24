use crate::program::{Binding, Bindings};
use std::collections::{BTreeMap, HashMap};

// Most scripts only have a few local bindings. Even a large scope can stay
// cheap when references mostly hit recently added names.
const MIN_INDEXED_BINDINGS: usize = 256;
const RECENT_BINDINGS: usize = 8;
const SCANS_BEFORE_INDEX: usize = 4;
const ABSENT: usize = usize::MAX;

#[derive(Default)]
pub(super) struct Scope<'s> {
    stack: Vec<(&'s str, Binding)>,
    index: Option<Box<Index<'s>>>,
    scanned: usize,
}

#[derive(Default)]
struct Index<'s> {
    latest: HashMap<&'s str, usize>,
    previous: Vec<usize>,
}

impl<'s> Index<'s> {
    fn push(&mut self, name: &'s str) {
        let old = self.latest.insert(name, self.previous.len());
        self.previous.push(old.unwrap_or(ABSENT));
    }

    fn pop(&mut self, name: &str) {
        let old = self.previous.pop().expect("indexed binding");
        if old == ABSENT {
            self.latest.remove(name);
        } else {
            *self.latest.get_mut(name).expect("indexed name") = old;
        }
    }
}

impl<'s> Scope<'s> {
    pub fn finish(self) -> Bindings<'s> {
        self.changes(0)
    }

    pub fn changes(&self, start: usize) -> Bindings<'s> {
        if start == self.stack.len() {
            return None;
        }
        let mut visible = BTreeMap::new();
        for &(name, binding) in &self.stack[start..] {
            visible.insert(name, binding);
        }
        Some(visible.into())
    }

    pub fn len(&self) -> usize {
        self.stack.len()
    }

    pub fn names(&self, start: usize, end: usize) -> impl Iterator<Item = &'s str> {
        self.stack[start..end].iter().map(|&(name, _)| name)
    }

    pub fn push(&mut self, item: (&'s str, Binding)) {
        if let Some(index) = &mut self.index {
            index.push(item.0);
        }
        self.stack.push(item);
    }

    pub fn truncate(&mut self, len: usize) {
        if let Some(index) = &mut self.index {
            for &(name, _) in self.stack[len..].iter().rev() {
                index.pop(name);
            }
        }
        self.stack.truncate(len);
    }

    pub fn lookup(&mut self, name: &str, end: usize) -> Option<Binding> {
        let bindings = &self.stack[..end];
        let find =
            |items: &[(&str, Binding)]| items.iter().rposition(|&(n, _)| n == name);
        if let Some(index) = &self.index {
            let mut i = *index.latest.get(name)?;
            // A format capture can use the caller's scope before arguments.
            while i >= end {
                i = *index.previous.get(i)?;
            }
            return Some(bindings[i].1);
        }
        if end < MIN_INDEXED_BINDINGS || end != self.stack.len() {
            return find(bindings).map(|i| bindings[i].1);
        }
        let cut = end - RECENT_BINDINGS;
        if let Some(i) = find(&bindings[cut..]) {
            return Some(bindings[cut + i].1);
        }
        if self.scanned >= end.saturating_mul(SCANS_BEFORE_INDEX) {
            let mut index = Box::<Index>::default();
            for &(name, _) in bindings {
                index.push(name);
            }
            let found = index.latest.get(name).map(|&i| bindings[i].1);
            self.index = Some(index);
            return found;
        }
        let found = find(&bindings[..cut]);
        self.scanned = self.scanned.saturating_add(found.map_or(end, |i| end - i));
        found.map(|i| bindings[i].1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_searches_activate_the_index_and_short_searches_do_not() {
        let names: Vec<_> = (0..2 * MIN_INDEXED_BINDINGS)
            .map(|i| format!("name{i}"))
            .collect();
        let mut scope = Scope::default();
        for name in &names {
            scope.push((name, Binding::Slot(scope.len())));
        }
        let saved = scope.len();
        for _ in 0..100 {
            assert!(matches!(
                scope.lookup(names.last().unwrap(), saved),
                Some(Binding::Slot(i)) if i == saved - 1
            ));
        }
        assert!(scope.index.is_none());
        for _ in 0..=SCANS_BEFORE_INDEX {
            assert!(scope.lookup("external", saved).is_none());
        }
        assert!(scope.index.is_some());

        scope.push((&names[0], Binding::Slot(saved)));
        scope.push(("parameter", Binding::Parameter(saved + 1)));
        assert!(matches!(
            scope.lookup(&names[0], saved),
            Some(Binding::Slot(0))
        ));
        assert!(matches!(
            scope.lookup(&names[0], saved + 2),
            Some(Binding::Slot(i)) if i == saved
        ));
        scope.truncate(saved);
        assert!(matches!(
            scope.lookup(&names[0], saved),
            Some(Binding::Slot(0))
        ));
        assert!(scope.lookup("parameter", saved).is_none());
    }
}
