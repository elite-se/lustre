//! Runs a node over a table of input values and returns a table of results.
//!
//! The tables are CSV text: a header with one name per column, then one row
//! per step. The result has the step number, the inputs and the outputs.

use std::collections::BTreeMap;

use crate::interp::{SimError, Simulator};
use crate::value::Value;
use crate::{Analysis, Span};

/// A table of text cells with a header.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Table {
    pub header: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

impl Table {
    /// Reads CSV text. Empty lines and lines that start with `#` are skipped.
    pub fn parse(text: &str) -> Result<Table, String> {
        let mut lines = text
            .lines()
            .enumerate()
            .filter(|(_, line)| !line.trim().is_empty() && !line.trim_start().starts_with('#'));
        let cells = |line: &str| -> Vec<String> {
            line.split(',').map(|cell| cell.trim().to_owned()).collect()
        };

        let Some((_, header)) = lines.next() else {
            return Ok(Table::default());
        };
        let header = cells(header);
        let mut rows = Vec::new();
        for (index, line) in lines {
            let row = cells(line);
            if row.len() != header.len() {
                return Err(format!(
                    "line {}: {} values, and the header names {} columns",
                    index + 1,
                    row.len(),
                    header.len()
                ));
            }
            rows.push(row);
        }
        Ok(Table { header, rows })
    }

    pub fn to_csv(&self) -> String {
        let mut text = self.header.join(",");
        text.push('\n');
        for row in &self.rows {
            text.push_str(&row.join(","));
            text.push('\n');
        }
        text
    }

    /// The table without the columns that `keep` rejects.
    pub fn select(&self, keep: impl Fn(&str) -> bool) -> Table {
        let kept: Vec<usize> = (0..self.header.len())
            .filter(|index| keep(&self.header[*index]))
            .collect();
        let pick = |row: &Vec<String>| kept.iter().map(|index| row[*index].clone()).collect();
        Table {
            header: pick(&self.header),
            rows: self.rows.iter().map(pick).collect(),
        }
    }
}

/// What became of one property during a run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PropertyResult {
    pub span: Span,
    /// The first step in which the property was false, counted from 0.
    pub violated_at: Option<usize>,
    /// The first step in which the property had no value.
    pub undefined_at: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    /// One row per step: the step number, the inputs, the outputs.
    pub table: Table,
    pub properties: Vec<PropertyResult>,
    /// The assertions that were false, with the first step in which they were.
    pub failed_assertions: Vec<(Span, usize)>,
}

/// Runs `node` on `inputs`.
///
/// The run has as many steps as `inputs` has rows, or `steps` if that is
/// given. A node without inputs has no rows to count, so `steps` is required
/// for it; a simulator that silently runs zero steps shows empty outputs for a
/// working node.
pub fn simulate(
    analysis: &Analysis,
    node: &str,
    inputs: &Table,
    steps: Option<usize>,
    constants: &BTreeMap<String, String>,
) -> Result<Run, SimError> {
    let message = |text: String| SimError {
        message: text,
        span: None,
    };
    let signature = analysis
        .symbols
        .nodes
        .get(node)
        .ok_or_else(|| message(format!("the program has no node `{node}`")))?;
    let (input_types, output_types) = (&signature.inputs, &signature.outputs);

    // Where each input stands in the table.
    let mut columns = Vec::new();
    for (name, _) in input_types {
        let column = inputs
            .header
            .iter()
            .position(|header| header == name)
            .ok_or_else(|| message(format!("the input table has no column for input `{name}`")))?;
        columns.push(column);
    }
    let steps = match (steps, input_types.is_empty()) {
        (Some(steps), true) => steps,
        (Some(steps), false) if steps <= inputs.rows.len() => steps,
        (Some(steps), false) => {
            return Err(message(format!(
                "{steps} steps were asked for, and the input table has {} rows",
                inputs.rows.len()
            )));
        }
        (None, false) => inputs.rows.len(),
        (None, true) => {
            return Err(message(format!(
                "node `{node}` has no inputs, so the number of steps must be given"
            )));
        }
    };

    let mut constant_values = BTreeMap::new();
    for (name, text) in constants {
        let ty = analysis
            .symbols
            .constants
            .get(name)
            .ok_or_else(|| message(format!("the program has no global constant `{name}`")))?;
        let value = Value::parse(text, ty)
            .map_err(|error| message(format!("constant `{name}`: {error}")))?;
        constant_values.insert(name.clone(), value);
    }

    let mut simulator = Simulator::new(analysis, node, &constant_values)?;
    let mut table = Table {
        header: std::iter::once("step".to_owned())
            .chain(input_types.iter().map(|(name, _)| name.clone()))
            .chain(output_types.iter().map(|(name, _)| name.clone()))
            .collect(),
        rows: Vec::new(),
    };
    let mut properties: Vec<PropertyResult> = Vec::new();
    let mut failed_assertions: Vec<(Span, usize)> = Vec::new();

    for step in 0..steps {
        let mut values = Vec::new();
        for ((name, ty), column) in input_types.iter().zip(&columns) {
            let text = &inputs.rows[step][*column];
            let value = Value::parse(text, ty)
                .map_err(|error| message(format!("step {step}, input `{name}`: {error}")))?;
            let index = values.len();
            if signature.constant_inputs[index] && step > 0 && *text != inputs.rows[0][*column] {
                return Err(message(format!(
                    "step {step}: input `{name}` is declared `const`, and its value changes"
                )));
            }
            values.push(value);
        }
        let result = simulator.step(&values).map_err(|mut error| {
            error.message = format!("step {step}: {}", error.message);
            error
        })?;

        table.rows.push(
            std::iter::once(step.to_string())
                .chain(values.iter().map(Value::to_string))
                .chain(result.outputs.iter().map(Value::to_string))
                .collect(),
        );
        for (index, (span, value)) in result.properties.into_iter().enumerate() {
            if properties.len() <= index {
                properties.push(PropertyResult {
                    span,
                    violated_at: None,
                    undefined_at: None,
                });
            }
            let property = &mut properties[index];
            match value {
                Value::Bool(false) => property.violated_at = property.violated_at.or(Some(step)),
                Value::Bool(true) => {}
                _ => property.undefined_at = property.undefined_at.or(Some(step)),
            }
        }
        for span in result.failed_assertions {
            if !failed_assertions.iter().any(|(seen, _)| *seen == span) {
                failed_assertions.push((span, step));
            }
        }
    }

    Ok(Run {
        table,
        properties,
        failed_assertions,
    })
}

/// The nodes that no other node calls, in source order.
pub fn root_nodes(analysis: &Analysis) -> Vec<String> {
    let mut called = Vec::new();
    analysis.program.for_each_expr(&mut |expr| {
        if let lustre_parser::ast::ExprKind::Call { callee, .. } = &expr.kind {
            called.push(callee.name.as_str());
        }
    });
    analysis
        .program
        .nodes()
        .map(|node| node.name.name.clone())
        .filter(|name| !called.contains(&name.as_str()))
        .collect()
}

/// The nodes marked as main, in source order.
pub fn main_nodes(analysis: &Analysis) -> Vec<String> {
    analysis
        .program
        .nodes()
        .filter(|node| node.is_main)
        .map(|node| node.name.name.clone())
        .collect()
}

/// The node to run when none is named: the one marked as main, or else the one
/// that no other node calls.
pub fn main_node(analysis: &Analysis) -> Result<String, String> {
    let marked: Vec<&str> = analysis
        .program
        .nodes()
        .filter(|node| node.is_main)
        .map(|node| node.name.name.as_str())
        .collect();
    if let [only] = marked.as_slice() {
        return Ok((*only).to_owned());
    }

    let mut called = Vec::new();
    analysis.program.for_each_expr(&mut |expr| {
        if let lustre_parser::ast::ExprKind::Call { callee, .. } = &expr.kind {
            called.push(callee.name.as_str());
        }
    });
    let top: Vec<&str> = analysis
        .program
        .nodes()
        .map(|node| node.name.name.as_str())
        .filter(|name| !called.contains(name))
        .collect();
    match top.as_slice() {
        [only] => Ok((*only).to_owned()),
        [] => Err("the program has no node to run".to_owned()),
        several => Err(format!(
            "the program has several top-level nodes; name one of them: {}",
            several.join(", ")
        )),
    }
}
