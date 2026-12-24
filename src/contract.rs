//! Checks the crate against the API spec in `tests/fixtures/openapi-<API_VERSION>.json`.
//!
//! - every endpoint of the spec has a method, with the same request and
//!   response schemas;
//! - every response schema read and written back keeps every field of the
//!   spec, and writes no field the spec does not have;
//! - every request writes only fields of its schema, and all required ones;
//! - the error codes, message states, and campaign states match the tables
//!   in the spec's description, and the callback example reads.

use std::collections::BTreeSet;

use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Map, Value, json};

use crate::types::{CampaignState, Category, Channel, MessageState, RouteType, Source};
use crate::{campaign, credit, message, sender, sms, voice, webhook};

fn spec() -> Value {
    let path = format!(
        "{}/tests/fixtures/openapi-{}.json",
        env!("CARGO_MANIFEST_DIR"),
        crate::API_VERSION
    );
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    serde_json::from_str(&text).unwrap()
}

fn schema<'a>(spec: &'a Value, name: &str) -> &'a Value {
    spec.pointer(&format!("/components/schemas/{name}"))
        .unwrap_or_else(|| panic!("no schema {name}"))
}

fn ref_name(value: &Value) -> Option<&str> {
    value
        .get("$ref")
        .and_then(Value::as_str)
        .and_then(|r| r.rsplit('/').next())
}

/// The schema itself, following `$ref` and choosing the non-null side of `oneOf`/`anyOf`/`allOf`.
fn resolve<'a>(spec: &'a Value, value: &'a Value) -> &'a Value {
    if let Some(name) = ref_name(value) {
        return resolve(spec, schema(spec, name));
    }
    for key in ["oneOf", "anyOf", "allOf"] {
        if let Some(options) = value.get(key).and_then(Value::as_array) {
            let chosen = options
                .iter()
                .find(|o| o.get("type").and_then(Value::as_str) != Some("null"))
                .unwrap();
            return resolve(spec, chosen);
        }
    }
    value
}

fn type_of(value: &Value) -> &str {
    match value.get("type") {
        Some(Value::String(t)) => t,
        Some(Value::Array(types)) => types
            .iter()
            .filter_map(Value::as_str)
            .find(|t| *t != "null")
            .unwrap_or("null"),
        _ if value.get("properties").is_some() => "object",
        _ => "",
    }
}

/// A value with every field of the schema filled.
fn sample(spec: &Value, value: &Value) -> Value {
    let value = resolve(spec, value);
    match type_of(value) {
        "object" => {
            let mut map = Map::new();
            for (key, field) in value
                .get("properties")
                .and_then(Value::as_object)
                .into_iter()
                .flatten()
            {
                map.insert(key.clone(), sample(spec, field));
            }
            Value::Object(map)
        }
        "array" => json!([sample(spec, value.get("items").unwrap_or(&Value::Null))]),
        "integer" => json!(1_767_225_600),
        "boolean" => json!(true),
        "string" => json!("x"),
        other => panic!("no sample for type {other:?} in {value}"),
    }
}

/// Every key path in the value, such as `jsa_message[].txt_uid`.
fn paths(value: &Value, prefix: &str, out: &mut BTreeSet<String>) {
    match value {
        Value::Object(map) => {
            for (key, field) in map {
                let path = format!("{prefix}{key}");
                out.insert(path.clone());
                paths(field, &format!("{path}."), out);
            }
        }
        Value::Array(items) => {
            for item in items {
                paths(item, &format!("{}[].", prefix.trim_end_matches('.')), out);
            }
        }
        _ => {}
    }
}

fn round_trip<T: DeserializeOwned + Serialize>(value: &Value) -> Value {
    let typed: T = serde_json::from_value(value.clone()).unwrap();
    serde_json::to_value(&typed).unwrap()
}

fn assert_same_fields(name: &str, spec_value: &Value, written: &Value) {
    let (mut expected, mut actual) = (BTreeSet::new(), BTreeSet::new());
    paths(spec_value, "", &mut expected);
    paths(written, "", &mut actual);
    let missing: Vec<_> = expected.difference(&actual).collect();
    let extra: Vec<_> = actual.difference(&expected).collect();
    assert!(
        missing.is_empty() && extra.is_empty(),
        "{name}: fields the crate drops {missing:?}, fields not in the spec {extra:?}"
    );
}

/// The endpoints: path, request schema, data schema of the response.
const ENDPOINTS: &[(&str, &str, &str)] = &[
    (sms::PATH_SEND, "SmsSendRequest", "SendResult"),
    (sms::PATH_BATCH, "SmsBatchRequest", "SendResult"),
    (sms::PATH_ESTIMATE, "SmsEstimateRequest", "EstimateResult"),
    (
        sms::PATH_BLOCKED_WORDS,
        "BlockedWordsRequest",
        "BlockedWordList",
    ),
    (sms::PATH_CHECK_TEXT, "TextCheckRequest", "TextCheck"),
    (voice::PATH_SEND, "VoiceSendRequest", "SendResult"),
    (voice::PATH_ESTIMATE, "VoiceSendRequest", "EstimateResult"),
    (voice::PATH_VOICES, "VoiceListRequest", "VoiceList"),
    (message::PATH_STATUS, "StatusRequest", "StatusList"),
    (message::PATH_LIST, "ListRequest", "MessageList"),
    (campaign::PATH_CANCEL, "CancelRequest", "Cancelled"),
    (credit::PATH_BALANCE, "BalanceRequest", "Balance"),
    (credit::PATH_RATES, "RatesRequest", "Rates"),
    (sender::PATH_LIST, "SenderListRequest", "SenderList"),
];

#[test]
fn the_fixture_is_the_api_version() {
    assert_eq!(
        spec().pointer("/info/version").and_then(Value::as_str),
        Some(crate::API_VERSION)
    );
}

#[test]
fn every_endpoint_has_a_method() {
    let spec = spec();
    let mut in_spec = BTreeSet::new();
    for (path, item) in spec["paths"].as_object().unwrap() {
        if path == "/api/v1/openapi.json" {
            continue;
        }
        let operation = &item["post"];
        assert!(operation.is_object(), "{path} is not POST");
        let request = ref_name(&operation["requestBody"]["content"]["application/json"]["schema"])
            .unwrap_or("");
        let envelope =
            ref_name(&operation["responses"]["200"]["content"]["application/json"]["schema"])
                .unwrap_or("");
        let data = ref_name(&schema(&spec, envelope)["properties"]["jso_data"])
            .map(str::to_string)
            .unwrap_or_else(|| {
                let data = &schema(&spec, envelope)["properties"]["jso_data"];
                ref_name(resolve(&spec, data))
                    .map(str::to_string)
                    .unwrap_or_else(|| envelope.trim_start_matches("Envelope_").to_string())
            });
        in_spec.insert((
            path.trim_start_matches("/api/v1/").to_string(),
            request.to_string(),
            data,
        ));
    }
    let in_crate: BTreeSet<_> = ENDPOINTS
        .iter()
        .map(|(p, req, res)| (p.to_string(), req.to_string(), res.to_string()))
        .collect();
    assert_eq!(in_crate, in_spec);
}

#[test]
fn responses_keep_every_field() {
    let spec = spec();
    let check = |name: &str, f: fn(&Value) -> Value| {
        let value = sample(&spec, schema(&spec, name));
        assert_same_fields(name, &value, &f(&value));
    };
    check("SendResult", round_trip::<sms::SendResult>);
    check("EstimateResult", round_trip::<sms::Estimate>);
    check("BlockedWordList", round_trip::<sms::BlockedWordList>);
    check("TextCheck", round_trip::<sms::TextCheck>);
    check("VoiceList", round_trip::<voice::VoiceList>);
    check("StatusList", round_trip::<message::StatusPage>);
    check("MessageList", round_trip::<message::MessagePage>);
    check("Cancelled", round_trip::<campaign::Cancelled>);
    check("Balance", round_trip::<credit::Balance>);
    check("Rates", round_trip::<credit::Rates>);
    check("SenderList", round_trip::<sender::SenderList>);
}

/// The request writes only fields of the schema (nested ones too), and every required one.
fn assert_request(spec: &Value, name: &str, written: &impl Serialize) {
    let written = serde_json::to_value(written).unwrap();
    let schema_value = schema(spec, name);
    let (mut allowed, mut actual) = (BTreeSet::new(), BTreeSet::new());
    paths(&sample(spec, schema_value), "", &mut allowed);
    paths(&written, "", &mut actual);
    let extra: Vec<_> = actual.difference(&allowed).collect();
    assert!(extra.is_empty(), "{name}: fields not in the spec {extra:?}");
    for required in schema_value
        .get("required")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let required = required.as_str().unwrap();
        assert!(
            written.get(required).is_some(),
            "{name}: required field {required} is missing"
        );
    }
}

#[test]
fn requests_write_only_fields_of_the_spec() {
    let spec = spec();
    let full_sms = sms::SmsSend::new(["0812345678"], "hi")
        .country("TH")
        .sender_domestic("A")
        .sender_international("B")
        .category(Category::Transactional)
        .schedule_at(1)
        .client_ref("r");
    assert_request(&spec, "SmsSendRequest", &full_sms);
    assert_request(
        &spec,
        "SmsSendRequest",
        &sms::SmsSend::new(["0812345678"], "hi"),
    );

    let full_batch = sms::SmsBatch::new()
        .message("0812345678", "hi")
        .country("TH")
        .sender_domestic("A")
        .sender_international("B")
        .category(Category::Promotional)
        .schedule_at(1)
        .client_ref("r");
    assert_request(&spec, "SmsBatchRequest", &full_batch);

    let category = Category::Transactional;
    let to = vec!["0812345678".to_string()];
    let messages = vec![sms::BatchMessage {
        txt_to: "0812345678".into(),
        txt_body: "hi".into(),
    }];
    let estimate = |body, to, messages| sms::EstimateWire {
        txt_body: body,
        jsa_to: to,
        jsa_message: messages,
        txt_country: Some("TH"),
        txt_sender_domestic: Some("A"),
        txt_sender_international: Some("B"),
        txt_category: Some(&category),
    };
    assert_request(
        &spec,
        "SmsEstimateRequest",
        &estimate(Some("hi"), Some(&to), None),
    );
    assert_request(
        &spec,
        "SmsEstimateRequest",
        &estimate(None, None, Some(&messages)),
    );

    assert_request(&spec, "BlockedWordsRequest", &sms::BlockedWordsRequest {});
    assert_request(
        &spec,
        "TextCheckRequest",
        &sms::TextCheckRequest { txt_body: "hi" },
    );

    let full_voice = |v: voice::VoiceSend| {
        v.to("0898765432")
            .country("TH")
            .caller("021234567")
            .schedule_at(1)
            .client_ref("r")
    };
    assert_request(
        &spec,
        "VoiceSendRequest",
        &full_voice(voice::VoiceSend::with_language(
            ["0812345678"],
            "hi",
            "th-TH",
        )),
    );
    assert_request(
        &spec,
        "VoiceSendRequest",
        &full_voice(voice::VoiceSend::with_voice(["0812345678"], "hi", "v")),
    );
    assert_request(
        &spec,
        "VoiceListRequest",
        &voice::VoiceListRequest {
            txt_language: Some("th-TH"),
        },
    );

    assert_request(
        &spec,
        "StatusRequest",
        &message::StatusQuery::messages(["M"]).page(2),
    );
    assert_request(&spec, "StatusRequest", &message::StatusQuery::campaign("C"));
    let list = message::ListQuery::new(1, 2)
        .channel(Channel::Sms)
        .state(MessageState::Failed)
        .source(Source::Api)
        .page(2);
    assert_request(&spec, "ListRequest", &list);

    assert_request(
        &spec,
        "CancelRequest",
        &campaign::CancelRequest {
            txt_campaign_uid: "C",
        },
    );
    assert_request(&spec, "BalanceRequest", &credit::BalanceRequest {});
    assert_request(
        &spec,
        "RatesRequest",
        &credit::RatesRequest {
            txt_country: Some("SG"),
        },
    );
    assert_request(
        &spec,
        "SenderListRequest",
        &sender::SenderListRequest {
            txt_route_type: Some(RouteType::Voice),
        },
    );
}

fn description() -> String {
    spec()
        .pointer("/info/description")
        .and_then(Value::as_str)
        .unwrap()
        .to_string()
}

#[test]
fn error_codes_match_the_table() {
    let description = description();
    let mut rows = 0;
    for line in description.lines() {
        let cells: Vec<_> = line
            .split('|')
            .map(str::trim)
            .filter(|c| !c.is_empty())
            .collect();
        if let [code, name] = cells[..] {
            if let (Ok(code), Some(name)) = (
                code.parse::<i64>(),
                name.strip_prefix('`').and_then(|n| n.strip_suffix('`')),
            ) {
                rows += 1;
                assert_eq!(
                    crate::ErrorCode::from_code(code).name(),
                    Some(name),
                    "error code {code}"
                );
            }
        }
    }
    assert_eq!(
        rows,
        crate::ErrorCode::KNOWN.len(),
        "the error code table has another number of codes"
    );
}

/// The comma-separated list of backticked words after the colon that follows `marker`.
fn listed(description: &str, marker: &str) -> Vec<String> {
    let line = description
        .lines()
        .find(|l| l.contains(marker))
        .unwrap_or_else(|| panic!("no line with {marker}"));
    let after = &line[line.find(marker).unwrap() + marker.len()..];
    let mut rest = after
        .split_once(':')
        .map(|(_, r)| r)
        .unwrap_or(after)
        .trim_start();
    let mut words = Vec::new();
    while let Some((word, tail)) = rest.strip_prefix('`').and_then(|r| r.split_once('`')) {
        words.push(word.to_string());
        match tail.strip_prefix(',') {
            Some(next) => rest = next.trim_start(),
            None => break,
        }
    }
    words
}

#[test]
fn states_match_the_spec() {
    let description = description();
    let sorted = |mut list: Vec<String>| {
        list.sort();
        list
    };
    let known = |list: &[&str]| sorted(list.iter().map(|s| s.to_string()).collect());
    assert_eq!(
        sorted(listed(&description, "สถานะของข้อความ (`txt_state`)")),
        known(MessageState::KNOWN)
    );
    assert_eq!(
        sorted(listed(&description, "สถานะของ campaign")),
        known(CampaignState::KNOWN)
    );
}

#[test]
fn the_callback_example_reads() {
    let description = description();
    let section = &description[description.find("## Callback").unwrap()..];
    let block = section
        .split("```json")
        .nth(1)
        .unwrap()
        .split("```")
        .next()
        .unwrap();
    let body: Value = serde_json::from_str(block).unwrap();
    let webhook::Event::MessageStatus(event) = webhook::parse(block.as_bytes()).unwrap() else {
        panic!("not message.status")
    };
    let mut written = serde_json::to_value(&event).unwrap();
    written["txt_event"] = json!(webhook::EVENT_MESSAGE_STATUS);
    assert_same_fields("callback example", &body, &written);
}
