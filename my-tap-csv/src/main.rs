use csv::StringRecord;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::HashMap, env, fs::File, io::BufReader};

#[derive(Serialize, Deserialize)]
struct Config {
    filepath: String,
    stream_name: String,
    primary_key: String,
}

#[derive(Serialize)]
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

#[derive(Serialize)]
struct Schema {
    properties: HashMap<String, PropertyType>,
}

#[derive(Serialize)]
struct PropertyType {
    #[serde(rename = "type")]
    type_name: String,
}

fn main() {
    let config_path = env::args().nth(1).expect("usage: my-tap-csv <config path>");

    let file = File::open(config_path).unwrap();
    let config: Config =
        serde_json::from_reader(BufReader::new(file)).expect("failed to parse config file");

    let file = File::open(&config.filepath).unwrap();
    let mut csv_reader = csv::Reader::from_reader(BufReader::new(file));

    let headers = csv_reader.headers().unwrap().clone();

    output_schema(&config, &headers);
    output_records(&config, &headers, &mut csv_reader);
}

fn output_schema(config: &Config, headers: &StringRecord) {
    let properties: HashMap<String, PropertyType> = headers
        .iter()
        .map(|header| {
            (
                header.to_string(),
                PropertyType {
                    type_name: "string".to_string(), // NOTE: Infer all types as string
                },
            )
        })
        .collect();

    let message = SingerMessage::Schema {
        stream: config.stream_name.clone(),
        schema: Schema { properties },
        key_properties: vec![config.primary_key.clone()],
    };

    println!("{}", serde_json::to_string(&message).unwrap());
}

fn output_records<T>(config: &Config, headers: &StringRecord, reader: &mut csv::Reader<T>)
where
    T: std::io::Read,
{
    for record in reader.records().map(|r| r.unwrap()) {
        let record_obj: HashMap<String, Value> = headers
            .iter()
            .enumerate()
            .map(|(i, header)| {
                let value = record
                    .get(i)
                    .map(|v| Value::String(v.to_string()))
                    .unwrap_or(Value::Null);
                (header.to_string(), value)
            })
            .collect();

        let message = SingerMessage::Record {
            stream: config.stream_name.clone(),
            record: record_obj,
        };

        println!("{}", serde_json::to_string(&message).unwrap());
    }
}
