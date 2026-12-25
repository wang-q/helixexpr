//! Column positions and binding width for one input source.
use crate::diagnostic::plain;
use helixexpr::{Kind, Session, Value, ast::ColumnRef};
use std::collections::{BTreeSet, HashMap};

pub struct Layout {
    pub names: Vec<String>,
    // Session's field parser takes one-based input positions.
    text: BTreeSet<usize>,
    // Both the mutation target and the reordered indices address slices.
    pub target: Option<usize>,
    order: Option<Vec<usize>>,
    bound_width: Option<usize>,
}

impl Layout {
    pub fn new(
        names: Vec<String>,
        selectors: &[ColumnRef],
        restore_order: Option<&[String]>,
    ) -> Result<Self, String> {
        // Resolve names before checking header compatibility. Positions are
        // checked against the actual record, which can be wider than its header.
        let text = selectors
            .iter()
            .map(|selector| match selector {
                ColumnRef::Index(i) => Ok(*i),
                ColumnRef::Name(name) => names
                    .iter()
                    .position(|n| n == name)
                    .map(|pos| pos + 1)
                    .ok_or_else(|| format!("Unknown text column {name:?}")),
                ColumnRef::WholeRow => unreachable!("validated column selector"),
            })
            .collect::<Result<_, String>>()?;
        let order = restore_order
            .filter(|first| *first != names)
            .map(|first| reorder(first, &names))
            .transpose()?;
        Ok(Self {
            names,
            text,
            order,
            target: None,
            bound_width: None,
        })
    }

    // Named files check this on the header. Other inputs check the first record.
    pub fn resolve_target(&mut self, name: &str) -> Result<(), String> {
        self.target = Some(
            self.names
                .iter()
                .position(|n| n == name)
                .ok_or("Unknown mutation target")?,
        );
        Ok(())
    }

    // The session outlives this layout. A new file always binds its first
    // record, even when the preceding file ended with the same width.
    pub fn bind<'a, 's>(
        &mut self,
        width: usize,
        script: &crate::Script<'s>,
        session: &'a mut Option<Session<'s>>,
    ) -> Result<&'a mut Session<'s>, String> {
        if self.bound_width != Some(width) {
            if self.target.is_some_and(|i| i >= width) {
                return Err("Missing mutation field".into());
            }
            let names: Vec<_> =
                self.names.iter().take(width).map(String::as_str).collect();
            if let Some(s) = session {
                s.rebind_with_width(&names, width).map_err(plain)?;
            } else {
                *session = Some(if let Some(plan) = &script.imports {
                    if let Some(&i) = self.text.last()
                        && i > width
                    {
                        plan.check_session(&script.expr, &names, width)
                            .map_err(|e| e.to_string())?;
                        return Err(format!("Missing text column @{i}"));
                    }
                    let mut env =
                        helixexpr::standard::Environment::native(crate::VERSION);
                    plan.session(
                        &script.expr,
                        &names,
                        width,
                        &mut |n, a| env.call_with_options(n, a),
                        &mut helixexpr::WorkBudget::default(),
                    )
                    .map_err(|e| e.to_string())?
                } else {
                    Session::new_with_width(&script.expr, &names, width, &[])
                        .map_err(plain)?
                });
            }
            if let Some(&i) = self.text.last()
                && i > width
            {
                return Err(format!("Missing text column @{i}"));
            }
            self.bound_width = Some(width);
        }
        Ok(session.as_mut().expect("bound input width"))
    }

    pub fn parse_field(&self, position: usize, field: &str) -> Result<Value, Kind> {
        if !field.is_empty() && self.text.contains(&position) {
            Ok(Value::Text(field.into()))
        } else {
            Value::parse_field(field)
        }
    }

    pub fn preserves_fields(&self) -> bool {
        self.target.is_none() && self.order.is_none()
    }

    pub fn output_indices(
        &self,
        width: usize,
    ) -> Result<impl Iterator<Item = usize> + '_, String> {
        let order = self.order.as_deref();
        if order.is_some_and(|indices| indices.len() != width) {
            return Err("Row width differs from reordered header".into());
        }
        Ok((0..width).map(move |i| order.map_or(i, |indices| indices[i])))
    }
}

// Match each occurrence once, including duplicate labels (TVA expr).
fn reorder(first: &[String], names: &[String]) -> Result<Vec<usize>, String> {
    let mut positions = HashMap::new();
    for (i, key) in names.iter().enumerate().rev() {
        positions.entry(key).or_insert_with(Vec::new).push(i);
    }
    first
        .iter()
        .map(|key| positions.get_mut(key)?.pop())
        .collect::<Option<Vec<_>>>()
        .filter(|v| v.len() == names.len())
        .ok_or_else(|| "Incompatible header".into())
}
