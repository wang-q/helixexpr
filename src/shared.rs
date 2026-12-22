//! Immutable data shared by programs, running expressions and their hosts.
use crate::{Value, diagnostic::LIMIT};
use std::{cmp::Ordering, collections::BTreeSet, fmt, ops::Deref, sync::Arc};

/// An immutable UTF-8 string. A clone shares the bytes and the scalar count.
/// Convert a `String` or `&str` with `.into()`; use `.to_string()` for a mutable copy.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SharedText(Arc<TextData>);

#[derive(PartialEq, Eq, PartialOrd, Ord, Hash)]
struct TextData {
    text: String,
    chars: usize,
}

impl SharedText {
    pub fn as_str(&self) -> &str {
        &self.0.text
    }

    /// Count Unicode scalar values in constant time. [str::len] counts bytes.
    pub fn char_len(&self) -> usize {
        self.0.chars
    }
}

impl From<String> for SharedText {
    fn from(text: String) -> Self {
        let chars = text.chars().count();
        Self(Arc::new(TextData { text, chars }))
    }
}

impl From<&str> for SharedText {
    fn from(text: &str) -> Self {
        Self::from(text.to_owned())
    }
}

impl Deref for SharedText {
    type Target = str;

    fn deref(&self) -> &str {
        self.as_str()
    }
}

impl AsRef<str> for SharedText {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl fmt::Debug for SharedText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.as_str().fmt(f)
    }
}

impl fmt::Display for SharedText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.as_str(), f)
    }
}

/// An immutable sequence of [Value]s. Cloning a list does not clone its items.
/// Construct one from a vector with `.into()` or from an iterator with `.collect()`.
#[derive(Clone)]
pub struct SharedList(Arc<ListData>);

struct ListData {
    items: Vec<Value>,
    info: ValueInfo,
}

impl SharedList {
    pub fn as_slice(&self) -> &[Value] {
        &self.0.items
    }

    /// Reuse uniquely owned storage, otherwise copy only the outer sequence.
    pub fn into_vec(self) -> Vec<Value> {
        match Arc::try_unwrap(self.0) {
            Ok(data) => data.items,
            Err(data) => data.items.clone(),
        }
    }

    // A temporary zip column can release its unused tail before a callback
    // runs. If another reader needs the column, keep sharing its storage.
    pub(super) fn trim_unshared_tail(&mut self, len: usize) {
        if len < self.len()
            && let Some(data) = Arc::get_mut(&mut self.0)
        {
            data.items.truncate(len);
            data.items.shrink_to_fit();
            data.info = ValueInfo::container(&data.items);
        }
    }
}

impl From<Vec<Value>> for SharedList {
    fn from(items: Vec<Value>) -> Self {
        let info = ValueInfo::container(&items);
        Self(Arc::new(ListData { items, info }))
    }
}

impl<const N: usize> From<[Value; N]> for SharedList {
    fn from(items: [Value; N]) -> Self {
        Self::from(Vec::from(items))
    }
}

impl FromIterator<Value> for SharedList {
    fn from_iter<I: IntoIterator<Item = Value>>(iter: I) -> Self {
        Self::from(iter.into_iter().collect::<Vec<_>>())
    }
}

impl Deref for SharedList {
    type Target = [Value];

    fn deref(&self) -> &[Value] {
        self.as_slice()
    }
}

impl AsRef<[Value]> for SharedList {
    fn as_ref(&self) -> &[Value] {
        self.as_slice()
    }
}

impl<'a> IntoIterator for &'a SharedList {
    type Item = &'a Value;
    type IntoIter = std::slice::Iter<'a, Value>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl IntoIterator for SharedList {
    type Item = Value;
    type IntoIter = std::vec::IntoIter<Value>;

    fn into_iter(self) -> Self::IntoIter {
        self.into_vec().into_iter()
    }
}

impl fmt::Debug for SharedList {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.as_slice().fmt(f)
    }
}

impl PartialEq for SharedList {
    fn eq(&self, other: &Self) -> bool {
        if self.len() != other.len() {
            return false;
        }
        if self.0.info.units <= LIMIT || other.0.info.units <= LIMIT {
            return self.as_slice() == other.as_slice();
        }
        self.compare_shared(other, |a, b| (a == b).then_some(Ordering::Equal))
            == Some(Ordering::Equal)
    }
}

impl SharedList {
    // Rust callers can compare two results too large to pass back into the
    // evaluator. Skip only pairs already compared in this walk. Even a list
    // compared with itself must first visit any NaN it contains.
    pub(super) fn compare_shared(
        &self,
        other: &Self,
        leaf: fn(&Value, &Value) -> Option<Ordering>,
    ) -> Option<Ordering> {
        #[derive(Default)]
        struct Seen {
            lists: BTreeSet<(*const ListData, *const ListData)>,
            texts: BTreeSet<(*const TextData, *const TextData)>,
        }

        fn visit(
            a: &SharedList,
            b: &SharedList,
            leaf: fn(&Value, &Value) -> Option<Ordering>,
            seen: &mut Seen,
        ) -> Option<Ordering> {
            if !seen.lists.insert((Arc::as_ptr(&a.0), Arc::as_ptr(&b.0))) {
                return Some(Ordering::Equal);
            }
            for (x, y) in a.iter().zip(b) {
                let order = match (x, y) {
                    (Value::List(xs), Value::List(ys)) => visit(xs, ys, leaf, seen),
                    (Value::Text(s), Value::Text(t)) => {
                        let pair = (Arc::as_ptr(&s.0), Arc::as_ptr(&t.0));
                        if pair.0 == pair.1 || !seen.texts.insert(pair) {
                            continue;
                        }
                        leaf(x, y)
                    }
                    _ => leaf(x, y),
                }?;
                if !order.is_eq() {
                    return Some(order);
                }
            }
            Some(a.len().cmp(&b.len()))
        }
        visit(self, other, leaf, &mut Seen::default())
    }
}

// Logical sizes count every occurrence even if many refer to the same storage.
// A small shared graph can describe more items than usize can represent.
// Saturating is sufficient because both quotas are smaller than usize::MAX.
#[derive(Clone, Copy)]
pub(super) struct ValueInfo {
    pub depth: usize,
    pub units: usize,
    pub retained: usize,
    pub has_function: bool,
}

impl ValueInfo {
    fn container<'a>(children: impl IntoIterator<Item = &'a Value>) -> Self {
        let mut info = Self {
            depth: 1,
            units: 1,
            retained: 1,
            has_function: false,
        };
        for child in children {
            let item = child.info();
            info.depth = info.depth.max(item.depth.saturating_add(1));
            info.units = info.units.saturating_add(item.units);
            info.retained = info.retained.saturating_add(item.retained);
            info.has_function |= item.has_function;
        }
        info
    }

    pub fn closure<'a>(captures: impl IntoIterator<Item = &'a Value>) -> Self {
        // A function is opaque when passed around. Retaining it keeps captures.
        Self {
            units: 1,
            has_function: true,
            ..Self::container(captures)
        }
    }
}

impl Value {
    pub(super) fn info(&self) -> ValueInfo {
        let units = match self {
            Self::Text(s) => 1 + s.len(),
            Self::List(xs) => return xs.0.info,
            Self::Lambda(f) => return f.info(),
            _ => 1,
        };
        ValueInfo {
            depth: 0,
            units,
            retained: units,
            has_function: false,
        }
    }
}
