//! Values as text: inputs read from CSV, runs written as CSV, and constants
//! given on a command line.
//!
//! A CSV table has a header with one name per column and one row per step.
//! Empty lines and lines that start with `#` are skipped. Values are written
//! as [`Value`]'s `Display` writes them, and read by [`Value::parse`]; the
//! commas inside an array, `[1, 2]`, do not separate cells.

use std::collections::BTreeMap;

use crate::Analysis;
use crate::trace::Trace;
use crate::typecheck::Signature;
use crate::value::Value;

/// Reads the inputs of a node from CSV: one entry per row, with one value per
/// input in the order of the declaration. Columns are found by name; others
/// are ignored, so the CSV of a whole run can serve as inputs.
pub fn read_inputs(signature: &Signature, csv: &str) -> Result<Vec<Vec<Value>>, String> {
    let (header, rows) = read_table(csv)?;
    let mut columns = Vec::new();
    for (name, _) in &signature.inputs {
        let column = header
            .iter()
            .position(|header| header == name)
            .ok_or_else(|| format!("no column for input `{name}`"))?;
        columns.push(column);
    }
    rows.iter()
        .enumerate()
        .map(|(step, row)| {
            signature
                .inputs
                .iter()
                .zip(&columns)
                .map(|((name, ty), column)| {
                    Value::parse(&row[*column], ty)
                        .map_err(|error| format!("step {step}, input `{name}`: {error}"))
                })
                .collect()
        })
        .collect()
}

/// Writes a trace as CSV, with the step number as its first column.
pub fn write_trace(trace: &Trace) -> String {
    let mut csv = std::iter::once("step")
        .chain(trace.columns.iter().map(|column| column.name.as_str()))
        .collect::<Vec<_>>()
        .join(",");
    csv.push('\n');
    for (step, values) in trace.steps.iter().enumerate() {
        let row: Vec<String> = std::iter::once(step.to_string())
            .chain(values.iter().map(Value::to_string))
            .collect();
        csv.push_str(&row.join(","));
        csv.push('\n');
    }
    csv
}

/// Reads values for the global constants of a program, given as text by name.
pub fn read_constants(
    analysis: &Analysis,
    texts: &BTreeMap<String, String>,
) -> Result<BTreeMap<String, Value>, String> {
    texts
        .iter()
        .map(|(name, text)| {
            let ty = analysis
                .symbols
                .constants
                .get(name)
                .ok_or_else(|| format!("the program has no global constant `{name}`"))?;
            let value =
                Value::parse(text, ty).map_err(|error| format!("constant `{name}`: {error}"))?;
            Ok((name.clone(), value))
        })
        .collect()
}

/// The header and the rows of a CSV table.
fn read_table(csv: &str) -> Result<(Vec<String>, Vec<Vec<String>>), String> {
    let mut lines = csv
        .lines()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty() && !line.trim_start().starts_with('#'));
    // An array, `[1, 2]`, is one cell.
    let cells = |line: &str| -> Vec<String> { crate::value::split_top_level(line) };

    let Some((_, header)) = lines.next() else {
        return Ok((Vec::new(), Vec::new()));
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
    Ok((header, rows))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Options;
    use crate::trace::{Column, Role};
    use crate::types::Type;

    #[test]
    fn inputs_are_read_by_column_name_and_other_columns_are_ignored() {
        let analysis = crate::analyze(
            "node n(a: int; b: bool) returns (y: int); let y = a; tel",
            &Options::default(),
        );
        let signature = &analysis.symbols.nodes["n"];
        let csv = "# a comment\nstep,b,y,a\n0,true,9,-3\n\n1,false,9,4\n";
        assert_eq!(
            read_inputs(signature, csv),
            Ok(vec![
                vec![Value::int(-3), Value::Bool(true)],
                vec![Value::int(4), Value::Bool(false)],
            ])
        );
        assert_eq!(
            read_inputs(signature, "a\n1\n"),
            Err("no column for input `b`".to_owned())
        );
        assert_eq!(
            read_inputs(signature, "a,b\n1,maybe\n"),
            Err("step 0, input `b`: `maybe` is not a value of type `bool`".to_owned())
        );
    }

    #[test]
    fn a_trace_is_written_with_its_step_numbers() {
        let column = |name: &str, ty, role| Column {
            name: name.to_owned(),
            ty,
            role,
        };
        let trace = Trace {
            columns: vec![
                column("tick", Type::Bool, Role::Input),
                column("n", Type::Int, Role::Output),
            ],
            steps: vec![
                vec![Value::Bool(true), Value::int(0)],
                vec![Value::Bool(false), Value::Nil],
            ],
        };
        assert_eq!(write_trace(&trace), "step,tick,n\n0,true,0\n1,false,_\n");
    }
}
