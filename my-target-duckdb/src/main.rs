use std::collections::HashMap;
use std::io::{self, BufRead};

use duckdb::types::Value as DuckValue;
use duckdb::{Connection, Result, params_from_iter};
use serde::Deserialize;
use serde_json::Value;

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
#[serde(tag = "type")]
enum SingerMessage {
    #[serde(rename = "SCHEMA")]
    Schema {
        stream: String,
        schema: Schema,
        key_properties: Vec<String>,
    },
    #[serde(rename = "RECORD")]
    Record {
        stream: String,
        record: HashMap<String, Value>,
    },
}

#[derive(Debug, Deserialize)]
struct Schema {
    properties: HashMap<String, PropertyType>,
}

#[derive(Debug, Deserialize)]
struct PropertyType {
    #[serde(rename = "type")]
    type_name: Value,
}

fn json_value_to_duck_value(value: &Value) -> DuckValue {
    match value {
        Value::Null => DuckValue::Null,
        Value::Bool(b) => DuckValue::Boolean(*b),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                DuckValue::BigInt(i)
            } else if let Some(f) = n.as_f64() {
                DuckValue::Double(f)
            } else {
                DuckValue::Text(n.to_string())
            }
        }
        Value::String(s) => DuckValue::Text(s.clone()),
        Value::Array(_) | Value::Object(_) => DuckValue::Text(value.to_string()),
    }
}

fn singer_type_to_duckdb(type_value: &Value) -> String {
    match type_value {
        Value::String(t) => match t.as_str() {
            "integer" => "INTEGER".to_string(),
            "number" => "DOUBLE".to_string(),
            "string" => "VARCHAR".to_string(),
            "boolean" => "BOOLEAN".to_string(),
            _ => "VARCHAR".to_string(),
        },
        Value::Array(types) => {
            for t in types {
                if let Value::String(type_str) = t {
                    if type_str != "null" {
                        return singer_type_to_duckdb(t);
                    }
                }
            }
            "VARCHAR".to_string()
        }
        _ => "VARCHAR".to_string(),
    }
}

fn create_table(conn: &Connection, stream: &str, schema: &Schema) -> Result<()> {
    let mut columns = Vec::new();
    for (name, prop) in &schema.properties {
        let duckdb_type = singer_type_to_duckdb(&prop.type_name);
        columns.push(format!("{} {}", name, duckdb_type));
    }

    let create_sql = format!(
        "CREATE TABLE IF NOT EXISTS {} ({})",
        stream,
        columns.join(", ")
    );

    conn.execute_batch(&create_sql)?;
    Ok(())
}

fn insert_record(conn: &Connection, stream: &str, record: &HashMap<String, Value>) -> Result<()> {
    let columns: Vec<String> = record.keys().cloned().collect();
    let placeholders: Vec<String> = (0..columns.len()).map(|_| "?".to_string()).collect();

    let insert_sql = format!(
        "INSERT INTO {} ({}) VALUES ({})",
        stream,
        columns.join(", "),
        placeholders.join(", ")
    );

    let values: Vec<DuckValue> = columns
        .iter()
        .map(|col| json_value_to_duck_value(&record[col]))
        .collect();
    conn.execute(&insert_sql, params_from_iter(values))?;

    Ok(())
}

fn main() -> Result<()> {
    let conn = Connection::open("target.duckdb")?;

    let stdin = io::stdin();
    let lines = stdin
        .lock()
        .lines()
        .map(|line| line.expect("Failed to read line"));

    for line in lines {
        let Ok(singer_message) = serde_json::from_str::<SingerMessage>(&line) else {
            continue; // ignore STATE
        };

        match singer_message {
            SingerMessage::Schema { stream, schema, .. } => {
                create_table(&conn, &stream, &schema)?;
            }
            SingerMessage::Record { stream, record } => {
                insert_record(&conn, &stream, &record)?;
            }
        }
    }

    Ok(())
}
