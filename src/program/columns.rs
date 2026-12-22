use super::{Id, Input};
use std::collections::HashMap;

pub(super) const MIN_INDEXED_COLUMNS: usize = 64;
const SCANS_BEFORE_INDEX: usize = 16;

// Used only while binding one layout. Ordinary lookups do not allocate.
pub(super) struct Columns<'a> {
    headers: &'a [&'a str],
    recent: Option<usize>,
    scanned: usize,
    index: Option<HashMap<&'a str, Option<usize>>>,
}

impl<'a> Columns<'a> {
    pub fn new(headers: &'a [&'a str]) -> Self {
        Self {
            headers,
            recent: None,
            scanned: 0,
            index: None,
        }
    }

    #[inline]
    pub fn find(
        &mut self,
        name: &'a str,
        inputs: &'a [(Id, Input)],
        session: bool,
    ) -> Option<usize> {
        // Keep the immediate match in the caller and the adaptive search
        // separate, so repeated use of column one stays inexpensive.
        if self.headers.first() == Some(&name) {
            return Some(0);
        }
        self.find_after_first(name, inputs, session)
    }

    fn find_after_first(
        &mut self,
        name: &'a str,
        inputs: &'a [(Id, Input)],
        session: bool,
    ) -> Option<usize> {
        if let Some(position) = self.recent
            && self.headers[position] == name
        {
            return Some(position);
        }
        if let Some(index) = &self.index {
            return index.get(name).copied().flatten();
        }
        if self.scanned >= self.headers.len().saturating_mul(SCANS_BEFORE_INDEX) {
            return self
                .build_index(inputs, session)
                .get(name)
                .copied()
                .flatten();
        }
        let position = self
            .headers
            .iter()
            .skip(1)
            .position(|&header| header == name)
            .map(|i| i + 1);
        self.scanned = self
            .scanned
            .saturating_add(position.map_or(self.headers.len(), |i| i + 1));
        self.recent = position;
        position
    }

    #[cold]
    fn build_index(
        &mut self,
        inputs: &'a [(Id, Input)],
        session: bool,
    ) -> &HashMap<&'a str, Option<usize>> {
        // Store only names this script uses. A very wide header may have few
        // relevant names. Keep the first occurrence and stop once all match.
        let mut matches = HashMap::new();
        for (_, input) in inputs {
            let name = match input {
                Input::Name(name) if !session || !name.starts_with("__") => name,
                Input::QuotedColumn(name) => name,
                _ => continue,
            };
            matches.entry(name.as_str()).or_insert(None);
        }
        let mut missing = matches.len();
        for (i, &header) in self.headers.iter().enumerate() {
            if let Some(position @ None) = matches.get_mut(header) {
                *position = Some(i);
                missing -= 1;
                if missing == 0 {
                    break;
                }
            }
        }
        self.index.insert(matches)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_repeated_long_scans_create_an_index_of_requested_names() {
        let mut headers = vec!["unused"; 1024];
        headers[990] = "other";
        headers[1020] = "last";
        headers[1022] = "last";
        let inputs = [
            (0, Input::Name("other".into())),
            (1, Input::Name("last".into())),
            (2, Input::QuotedColumn("__absent".into())),
            (3, Input::Name("__session".into())),
        ];
        let mut columns = Columns::new(&headers);
        for _ in 0..105 {
            assert_eq!(columns.find("last", &inputs, true), Some(1020));
        }
        assert!(columns.index.is_none());
        for _ in 0..SCANS_BEFORE_INDEX + 2 {
            assert_eq!(columns.find("other", &inputs, true), Some(990));
            assert_eq!(columns.find("last", &inputs, true), Some(1020));
        }
        let index = columns.index.as_ref().unwrap();
        assert_eq!(index.len(), 3);
        assert_eq!(index["last"], Some(1020));
        assert_eq!(index["__absent"], None);
        assert!(!index.contains_key("unused"));
        assert_eq!(columns.find("__absent", &inputs, true), None);
    }
}
