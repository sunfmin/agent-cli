//! `help openapi`: the HTTP API as an OpenAPI 3.1 document, derived from
//! the tool's clap tree, as `help api` is, and from its `Request` and
//! `Answer` types, by `schemars`. `notes` (`tests/bin/notes.rs`) answers
//! it; `tests/openapi` holds OpenAPI 3.1's own schemas, so it is checked
//! against them without the network.

use std::process::Command;

use agent_cli_runtime::{Entry, Refusal, Table, Undo, serve::Api};
use schemars::JsonSchema;
use serde_json::{Value, json};

/// Runs `notes help <topic>`: what it printed.
fn help(topic: &str) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_notes"))
        .args(["help", topic])
        .output()
        .unwrap();
    assert!(output.status.success(), "notes help {topic} failed");
    String::from_utf8(output.stdout).unwrap()
}

fn openapi() -> Value {
    serde_json::from_str(&help("openapi")).unwrap()
}

/// OpenAPI 3.1's schema of a document whose schemas are JSON Schema
/// 2020-12 (its "schema-base"), each file of it under the URL it names.
fn oas_schema() -> (boon::Schemas, boon::SchemaIndex) {
    let files = [
        include_str!("openapi/schema.json"),
        include_str!("openapi/schema-base.json"),
        include_str!("openapi/dialect-base.json"),
        include_str!("openapi/meta-base.json"),
    ];
    let mut compiler = boon::Compiler::new();
    for file in files {
        let schema: Value = serde_json::from_str(file).unwrap();
        let url = schema["$id"].as_str().unwrap().to_owned();
        compiler.add_resource(&url, schema).unwrap();
    }
    let mut schemas = boon::Schemas::new();
    let base = "https://spec.openapis.org/oas/3.1/schema-base/2022-10-07";
    let index = compiler.compile(base, &mut schemas).unwrap();
    (schemas, index)
}

/// Panics, saying why, unless `document` is an OpenAPI 3.1 document.
fn assert_openapi(document: &Value) {
    let (schemas, index) = oas_schema();
    if let Err(error) = schemas.validate(document, index) {
        panic!("not an OpenAPI 3.1 document: {error:#}");
    }
}

#[test]
fn notes_openapi_is_an_openapi_3_1_document_and_a_broken_one_is_not() {
    let (schemas, index) = oas_schema();
    let document = openapi();
    if let Err(error) = schemas.validate(&document, index) {
        panic!("not an OpenAPI 3.1 document: {error:#}");
    }
    let mut version = document.clone();
    version["openapi"] = Value::from("3.0.3");
    assert!(schemas.validate(&version, index).is_err());
    let mut schema = document;
    schema["components"]["schemas"]["Request"] = Value::from(1);
    assert!(schemas.validate(&schema, index).is_err());
}

#[test]
fn openapi_has_each_path_help_api_lists_and_no_other() {
    let listed: Vec<String> = help("api")
        .lines()
        .map(|line| {
            let path = line.strip_prefix("- `POST ").unwrap();
            path[..path.find('`').unwrap()].to_owned()
        })
        .collect();
    let document = openapi();
    let paths: Vec<String> = document["paths"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    let mut sorted = listed.clone();
    sorted.sort();
    assert_eq!(paths, sorted);
    assert_eq!(listed.len(), 13);
    for path in &listed {
        let operation = &document["paths"][path]["post"];
        assert_eq!(operation["operationId"], path.as_str());
    }
}

#[test]
fn each_operation_takes_its_command_s_request_and_answers_the_answer_or_a_refusal() {
    let document = openapi();
    let add = &document["paths"]["/note/add"]["post"];
    assert_eq!(add["summary"], "Adds a note.");
    let json = |schema: &str| serde_json::json!({ "application/json": { "schema": { "$ref": format!("#/components/schemas/{schema}") } } });
    assert_eq!(add["requestBody"]["content"], json("NoteAdd"));
    assert_eq!(add["responses"]["200"]["content"], json("Answer"));
    assert_eq!(add["responses"]["4XX"]["content"], json("Refusal"));
    assert_eq!(add["responses"]["5XX"]["content"], json("Refusal"));
    let count = &document["paths"]["/note/count"]["post"];
    let ndjson = &count["requestBody"]["content"]["application/x-ndjson"]["schema"];
    assert_eq!(ndjson["$ref"], "#/components/schemas/NoteCount");
    let schemas = &document["components"]["schemas"];
    assert_eq!(schemas["NoteAdd"]["title"], "note add");
    assert_eq!(
        schemas["NoteAdd"]["properties"]["command"]["const"],
        "note_add"
    );
    // A verb of a group mounted as a newtype: `job show`.
    let show = &schemas["JobShow"]["properties"];
    assert_eq!(
        (&show["command"]["const"], &show["verb"]["const"]),
        (&json!("job"), &json!("show"))
    );
    // No two operations take the same body.
    let paths = document["paths"].as_object().unwrap();
    let bodies: std::collections::HashSet<&str> = paths
        .values()
        .map(|path| {
            let content = path["post"]["requestBody"]["content"].as_object().unwrap();
            let (_, body) = content.iter().next().unwrap();
            let schema = &body["schema"];
            let reference = schema
                .get("$ref")
                .unwrap_or(&schema["properties"]["request"]["$ref"]);
            reference.as_str().unwrap()
        })
        .collect();
    assert_eq!(bodies.len(), paths.len(), "{bodies:?}");
    let request = &document["components"]["schemas"]["Request"]["oneOf"][0];
    assert_eq!(request["properties"]["command"]["const"], "note_add");
    assert_eq!(request["properties"]["text"]["type"], "string");
}

#[test]
fn a_command_with_a_file_parameter_takes_multipart_the_request_and_the_file() {
    let document = openapi();
    let attach = &document["paths"]["/note/attach"]["post"];
    let content = attach["requestBody"]["content"].as_object().unwrap();
    assert_eq!(content.keys().collect::<Vec<_>>(), ["multipart/form-data"]);
    let multipart = &content["multipart/form-data"];
    let schema = &multipart["schema"];
    assert_eq!(schema["required"], serde_json::json!(["request", "photo"]));
    assert_eq!(
        schema["properties"]["request"]["$ref"],
        "#/components/schemas/NoteAttach"
    );
    let photo = &schema["properties"]["photo"];
    assert_eq!(photo["type"], "string");
    assert_eq!(photo["contentMediaType"], "application/octet-stream");
    assert!(
        photo["description"]
            .as_str()
            .unwrap()
            .contains("at most 1048576 bytes")
    );
    assert_eq!(
        multipart["encoding"]["request"]["contentType"],
        "application/json"
    );
    // In the Request, the file is the name of its part.
    let requests = document["components"]["schemas"]["Request"]["oneOf"]
        .as_array()
        .unwrap();
    let request = requests
        .iter()
        .find(|request| request["properties"]["command"]["const"] == "note_attach")
        .unwrap();
    assert_eq!(request["properties"]["photo"]["type"], "string");
    // A command without one takes JSON.
    let list = &document["paths"]["/note/list"]["post"]["requestBody"]["content"];
    assert!(list.get("application/json").is_some());
}

/// The codes a fault of `refusal` may have.
fn codes(refusal: &Value) -> Vec<String> {
    let code = &refusal["properties"]["faults"]["items"]["properties"]["code"];
    let codes = code["enum"].as_array().unwrap();
    codes
        .iter()
        .map(|code| code.as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn a_refusal_s_codes_are_the_runtime_s_then_the_tool_s_own() {
    let runtime: Vec<String> = Refusal::ENTRIES
        .iter()
        .map(|entry| entry.name.to_owned())
        .collect();
    let document = openapi();
    assert_eq!(
        codes(&document["components"]["schemas"]["Refusal"]),
        runtime
    );
    let own = [
        Entry {
            name: "usage",
            markdown: "The arguments do not parse.",
        },
        Entry {
            name: "store",
            markdown: "The runtime's own code, listed once.",
        },
    ];
    let document = Api::new(&tool(), &[]).openapi::<before::Request, Answer>(&own);
    let mut expected = runtime;
    expected.push("usage".to_owned());
    assert_eq!(
        codes(&document["components"]["schemas"]["Refusal"]),
        expected
    );
}

fn tool() -> clap::Command {
    clap::Command::new("tool")
        .version("1.2.3")
        .about("Does one thing.")
        .subcommand(clap::Command::new("add").about("Adds one."))
}

/// A tool's answer, one of its fields marked personal.
#[derive(JsonSchema)]
#[allow(dead_code)]
struct Answer {
    id: i64,
    #[schemars(extend("x-personal" = "phone"))]
    phone: String,
}

/// A tool's request, before a field is added to it.
mod before {
    #[derive(schemars::JsonSchema)]
    #[serde(tag = "command", rename_all = "snake_case")]
    #[allow(dead_code)]
    pub enum Request {
        Add { text: String },
    }
}

/// The same request, `tag` added to `add`.
mod after {
    #[derive(schemars::JsonSchema)]
    #[serde(tag = "command", rename_all = "snake_case")]
    #[allow(dead_code)]
    pub enum Request {
        Add { text: String, tag: Option<String> },
    }
}

#[test]
fn a_field_added_to_the_request_is_in_the_document_and_nothing_else() {
    let api = Api::new(&tool(), &[]);
    let before = api.openapi::<before::Request, Answer>(&[]);
    let mut after = api.openapi::<after::Request, Answer>(&[]);
    assert_ne!(after, before);
    let add = &mut after["components"]["schemas"]["Request"]["oneOf"][0]["properties"];
    let tag = add.as_object_mut().unwrap().remove("tag").unwrap();
    assert_eq!(tag["type"], serde_json::json!(["string", "null"]));
    let add = &mut after["components"]["schemas"]["Add"]["properties"];
    assert_eq!(add.as_object_mut().unwrap().remove("tag").unwrap(), tag);
    assert_eq!(after, before);
    // The answer's field marked personal is marked so in the document.
    let fields = &after["components"]["schemas"]["Answer"]["properties"];
    assert_eq!(fields["phone"]["x-personal"], "phone");
    assert!(fields["id"].get("x-personal").is_none());
    assert_openapi(&after);
    assert_eq!(after["info"]["title"], "tool");
    assert_eq!(after["info"]["version"], "1.2.3");
    assert_eq!(after["paths"]["/add"]["post"]["summary"], "Adds one.");
}

/// An answer whose fields are any JSON: `schemars` gives each the boolean
/// schema `true`.
#[derive(JsonSchema)]
#[allow(dead_code)]
struct Exported {
    version: Value,
    tables: Vec<Value>,
}

/// Each boolean schema found under a `properties` or an `items` of
/// `schema`, by its path.
fn boolean_schemas(schema: &Value, path: &str, found: &mut Vec<String>) {
    match schema {
        Value::Object(map) => {
            for (key, value) in map {
                let here = format!("{path}/{key}");
                let schemas: Vec<(String, &Value)> = match (key.as_str(), value) {
                    ("properties", Value::Object(properties)) => properties
                        .iter()
                        .map(|(name, property)| (format!("{here}/{name}"), property))
                        .collect(),
                    ("items", item) => vec![(here.clone(), item)],
                    _ => Vec::new(),
                };
                for (at, schema) in &schemas {
                    if schema.is_boolean() {
                        found.push(at.clone());
                    }
                }
                boolean_schemas(value, &here, found);
            }
        }
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                boolean_schemas(item, &format!("{path}/{index}"), found);
            }
        }
        _ => {}
    }
}

#[test]
fn no_property_or_item_is_a_boolean_schema_a_client_generator_refuses() {
    let document = Api::new(&tool(), &[]).openapi::<before::Request, Exported>(&[]);
    let mut found = Vec::new();
    boolean_schemas(&document, "", &mut found);
    assert!(found.is_empty(), "boolean schemas at {found:?}");
    let fields = &document["components"]["schemas"]["Exported"]["properties"];
    assert_eq!(fields["version"], serde_json::json!({}));
    assert_eq!(fields["tables"]["items"], serde_json::json!({}));
    assert_openapi(&document);
}

/// A write's answer: its `undo` beside `changed`, and no other field.
#[derive(JsonSchema)]
#[serde(deny_unknown_fields)]
#[allow(dead_code)]
struct Written {
    changed: bool,
    #[serde(default, skip_serializing_if = "Undo::is_unchanged")]
    undo: Undo,
}

/// Each object of `schema` that has an `anyOf` or `oneOf` with a branch
/// `{"type": "null"}`, by its path.
fn null_branches(schema: &Value, path: &str, found: &mut Vec<String>) {
    match schema {
        Value::Object(map) => {
            for key in ["anyOf", "oneOf"] {
                let branches = map.get(key).and_then(Value::as_array);
                let null = |branch: &Value| branch["type"] == "null";
                if branches.is_some_and(|branches| branches.iter().any(null)) {
                    found.push(format!("{path}/{key}"));
                }
            }
            for (key, value) in map {
                null_branches(value, &format!("{path}/{key}"), found);
            }
        }
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                null_branches(item, &format!("{path}/{index}"), found);
            }
        }
        _ => {}
    }
}

/// Whether `instance` is valid against the schema at `pointer` of
/// `document`.
fn valid_at(document: &Value, pointer: &str, instance: &Value) -> bool {
    let url = "https://example.com/openapi.json";
    let mut compiler = boon::Compiler::new();
    compiler.set_default_draft(boon::Draft::V2020_12);
    compiler.add_resource(url, document.clone()).unwrap();
    let mut schemas = boon::Schemas::new();
    let index = compiler
        .compile(&format!("{url}#{pointer}"), &mut schemas)
        .unwrap();
    schemas.validate(instance, index).is_ok()
}

#[test]
fn a_write_s_undo_is_an_array_or_null_with_no_null_branch_a_client_generator_drops() {
    let document = Api::new(&tool(), &[]).openapi::<before::Request, Written>(&[]);
    let mut found = Vec::new();
    null_branches(&document["components"], "", &mut found);
    assert!(found.is_empty(), "null branches at {found:?}");
    let written = "/components/schemas/Written";
    assert_eq!(
        document["components"]["schemas"]["Written"]["additionalProperties"],
        false
    );
    for answer in [
        json!({ "changed": true, "undo": ["tool remove 1"] }),
        json!({ "changed": true, "undo": null }),
        json!({ "changed": false }),
    ] {
        assert!(valid_at(&document, written, &answer), "{answer} refused");
    }
    for answer in [
        json!({ "changed": true, "undo": "tool remove 1" }),
        json!({ "changed": true, "undo": [1] }),
        json!({ "changed": true, "undo": null, "other": 1 }),
    ] {
        assert!(!valid_at(&document, written, &answer), "{answer} admitted");
    }
    // `notes`, a tool with writes, answers none either.
    let mut found = Vec::new();
    null_branches(&openapi()["components"], "", &mut found);
    assert!(found.is_empty(), "notes: null branches at {found:?}");
}

/// A tool whose one command takes a file parameter given several times, one
/// it may go without, and one it needs.
#[derive(clap::Parser)]
struct Filed {
    #[command(subcommand)]
    command: Feedback,
}

#[derive(clap::Subcommand)]
enum Feedback {
    /// Sends feedback.
    Feedback {
        #[arg(long)]
        screenshot: Vec<agent_cli_runtime::file::FileArg>,
        #[arg(long)]
        diagnostics: Option<agent_cli_runtime::file::FileArg>,
        #[arg(long)]
        log: agent_cli_runtime::file::FileArg,
    },
}

#[test]
fn a_repeated_file_part_is_an_array_and_only_a_needed_one_is_required() {
    let api = Api::new(&<Filed as clap::CommandFactory>::command(), &[])
        .repeating("screenshot", 3)
        .files_together_up_to(5000);
    let document = api.openapi::<before::Request, Answer>(&[]);
    let body = &document["paths"]["/feedback"]["post"]["requestBody"]["content"];
    let schema = &body["multipart/form-data"]["schema"];
    assert_eq!(schema["required"], json!(["request", "log"]));
    assert_eq!(
        schema["description"],
        "The body's files are at most 5000 bytes together."
    );
    let screenshot = &schema["properties"]["screenshot"];
    assert_eq!(
        (&screenshot["type"], &screenshot["maxItems"]),
        (&json!("array"), &json!(3))
    );
    assert_eq!(
        screenshot["items"]["contentMediaType"],
        "application/octet-stream"
    );
    assert_eq!(schema["properties"]["diagnostics"]["type"], "string");
}

/// A tool of two groups, `a` and `b`, each with its verbs.
#[derive(clap::Parser)]
struct Grouped {
    #[command(subcommand)]
    command: Group,
}

#[derive(clap::Subcommand)]
enum Group {
    #[command(subcommand)]
    A(AVerbs),
    #[command(subcommand)]
    B(BVerbs),
}

#[derive(clap::Subcommand)]
enum AVerbs {
    /// Does x.
    X {
        #[arg(long)]
        photo: agent_cli_runtime::file::FileArg,
        n: i64,
    },
    /// Does y.
    Y,
}

#[derive(clap::Subcommand)]
enum BVerbs {
    /// Does z.
    Z { flag: bool },
}

/// Its `Request`, tagged as the skeleton's is: `command` the group, `verb`
/// the verb, a group's verbs mounted as a newtype or flattened beside the
/// group's own fields.
mod grouped {
    #[derive(schemars::JsonSchema)]
    #[serde(tag = "command", rename_all = "snake_case")]
    #[allow(dead_code)]
    pub enum Request {
        A(AVerb),
        B {
            #[serde(flatten)]
            verb: BVerb,
            dir: Option<String>,
        },
    }

    #[derive(schemars::JsonSchema)]
    #[serde(tag = "verb", rename_all = "snake_case")]
    #[allow(dead_code)]
    pub enum AVerb {
        /// Does x.
        X {
            photo: String,
            n: i64,
        },
        Y,
    }

    #[derive(schemars::JsonSchema)]
    #[serde(tag = "verb", rename_all = "snake_case")]
    #[allow(dead_code)]
    pub enum BVerb {
        Z { flag: bool },
    }
}

#[test]
fn each_operation_s_body_is_its_own_command_s_part_of_the_request() {
    let api = Api::new(&<Grouped as clap::CommandFactory>::command(), &[]);
    let document = api.openapi::<grouped::Request, Answer>(&[]);
    let schemas = &document["components"]["schemas"];
    let body = |path: &str| &document["paths"][path]["post"]["requestBody"]["content"];
    // `a x`, with a file parameter: its multipart `request` part.
    let x = &body("/a/x")["multipart/form-data"]["schema"]["properties"]["request"];
    assert_eq!(x["$ref"], "#/components/schemas/AX");
    let ax = &schemas["AX"];
    assert_eq!(ax["title"], "a x");
    assert_eq!(ax["description"], "Does x.");
    let mut fields: Vec<&String> = ax["properties"].as_object().unwrap().keys().collect();
    fields.sort();
    assert_eq!(fields, ["command", "n", "photo", "verb"]);
    assert_eq!(ax["properties"]["command"]["const"], "a");
    assert_eq!(ax["properties"]["verb"]["const"], "x");
    let mut required: Vec<&str> = ax["required"]
        .as_array()
        .unwrap()
        .iter()
        .map(|field| field.as_str().unwrap())
        .collect();
    required.sort();
    assert_eq!(required, ["command", "n", "photo", "verb"]);
    // `a y` and `b z` as JSON, each its own; `b`'s fields beside its verb's.
    let y = &body("/a/y")["application/json"]["schema"];
    assert_eq!(y["$ref"], "#/components/schemas/AY");
    let z = &body("/b/z")["application/json"]["schema"];
    assert_eq!(z["$ref"], "#/components/schemas/BZ");
    let mut fields: Vec<&String> = schemas["BZ"]["properties"]
        .as_object()
        .unwrap()
        .keys()
        .collect();
    fields.sort();
    assert_eq!(fields, ["command", "dir", "flag", "verb"]);
    // A body of each is what serde writes; one of another command is not.
    let ax = "/components/schemas/AX";
    let sent = json!({ "command": "a", "verb": "x", "photo": "photo", "n": 1 });
    assert!(valid_at(&document, ax, &sent));
    assert!(!valid_at(
        &document,
        ax,
        &json!({ "command": "a", "verb": "y" })
    ));
    let bz = "/components/schemas/BZ";
    let sent = json!({ "command": "b", "verb": "z", "flag": true, "dir": null });
    assert!(valid_at(&document, bz, &sent));
    // The `Request` stays, the union of them; the document is still OpenAPI.
    assert!(schemas["Request"]["oneOf"].is_array());
    assert_openapi(&document);
}

#[test]
fn a_path_whose_command_the_request_does_not_tag_takes_the_whole_request() {
    let document = Api::new(&tool(), &[]).openapi::<grouped::Request, Answer>(&[]);
    let add = &document["paths"]["/add"]["post"]["requestBody"]["content"];
    assert_eq!(
        add["application/json"]["schema"]["$ref"],
        "#/components/schemas/Request"
    );
}

/// A tool with operators: `add` a write of `support`, `list` a read of
/// `reader`, `purge` irreversible, of `admin`, and `health` open to anyone.
#[derive(clap::Parser)]
struct Operated {
    #[command(subcommand)]
    command: Commands,
}

#[derive(clap::Subcommand)]
enum Commands {
    /// Adds one.
    Add { text: String, n: i64 },
    /// Lists them.
    List,
    /// Removes one for good.
    Purge { id: i64 },
    /// Attaches a photo.
    Attach {
        #[arg(long)]
        photo: agent_cli_runtime::file::FileArg,
    },
    /// Answers whether it serves.
    Health,
    #[command(subcommand)]
    Session(agent_cli_runtime::session::SessionCommand),
}

mod operated {
    use agent_cli_runtime::{
        ROLES,
        operator::{Confirm, Needs, Operated},
        session::SessionCommand,
    };

    #[derive(Clone, schemars::JsonSchema, serde::Deserialize)]
    #[serde(tag = "command", rename_all = "snake_case")]
    #[allow(dead_code)]
    pub enum Request {
        Add {
            text: String,
            n: i64,
            tags: Option<Vec<String>>,
        },
        List,
        Purge {
            id: i64,
            #[serde(flatten)]
            confirm: Confirm,
        },
        Attach {
            photo: agent_cli_runtime::File,
        },
        Health,
        Session(SessionCommand),
    }

    impl Operated for Request {
        fn needs(&self) -> Needs {
            let [reader, support, admin] = ROLES;
            match self {
                Request::List | Request::Health | Request::Session(_) => Needs::read(reader),
                Request::Add { .. } | Request::Attach { .. } => Needs::write(support),
                Request::Purge { .. } => Needs::irreversible(admin),
            }
        }

        fn confirm(&mut self) -> Option<String> {
            None
        }
    }
}

fn operated_api() -> Api {
    Api::new(&<Operated as clap::CommandFactory>::command(), &[])
}

#[test]
fn an_operators_tool_declares_its_credential_and_each_command_s_role() {
    use agent_cli_runtime::{operator::needs_of, serve::Scheme};
    let api = operated_api().guarded(
        &[Scheme::Operator(needs_of::<operated::Request>)],
        &["/health"],
    );
    let document = api.openapi::<operated::Request, Answer>(&[]);
    assert_openapi(&document);
    assert_eq!(
        document["components"]["securitySchemes"],
        json!({ "operator": { "type": "apiKey", "in": "header", "name": "X-Operator-Token" } })
    );
    let operation = |path: &str| document["paths"][path]["post"].clone();
    for (path, role, kind) in [
        ("/add", "support", "a write"),
        ("/list", "reader", "a read"),
        ("/purge", "admin", "--confirm"),
        ("/attach", "support", "a write"),
    ] {
        let operation = operation(path);
        assert_eq!(operation["security"], json!([{ "operator": [] }]), "{path}");
        assert_eq!(operation["x-role"], role, "{path}");
        let description = operation["description"].as_str().unwrap();
        assert!(description.contains(&format!("`{role}`")), "{description}");
        assert!(description.contains(kind), "{description}");
    }
    let health = operation("/health");
    assert!(health.get("security").is_none(), "{health}");
    assert!(health.get("x-role").is_none(), "{health}");
    // Without operators, nothing of them.
    let plain = operated_api().openapi::<operated::Request, Answer>(&[]);
    assert!(plain["components"].get("securitySchemes").is_none());
    let text = plain.to_string();
    assert!(!text.contains("\"security\"") && !text.contains("x-role"));
}

#[test]
fn a_tool_with_sessions_and_operators_takes_either_credential_and_opens_a_refresh() {
    use agent_cli_runtime::{operator::needs_of, serve::Scheme};
    let api = operated_api().guarded(
        &[
            Scheme::Operator(needs_of::<operated::Request>),
            Scheme::Bearer,
        ],
        &[],
    );
    let document = api.openapi::<operated::Request, Answer>(&[]);
    assert_openapi(&document);
    assert_eq!(
        document["components"]["securitySchemes"]["bearer"],
        json!({ "type": "http", "scheme": "bearer" })
    );
    let add = &document["paths"]["/add"]["post"];
    assert_eq!(
        add["security"],
        json!([{ "operator": [] }, { "bearer": [] }])
    );
    assert_eq!(add["x-role"], "support");
    let refresh = &document["paths"]["/session/refresh"]["post"];
    assert!(refresh.get("security").is_none(), "{refresh}");
    let revoke = &document["paths"]["/session/revoke"]["post"];
    assert_eq!(revoke["x-role"], "reader");
    // Sessions alone: the bearer, and no role.
    let bearer = operated_api().guarded(&[Scheme::Bearer], &[]);
    let document = bearer.openapi::<operated::Request, Answer>(&[]);
    assert_eq!(
        document["paths"]["/add"]["post"]["security"],
        json!([{ "bearer": [] }])
    );
    assert!(document["paths"]["/add"]["post"].get("x-role").is_none());
}

/// A tool whose every command has a required field of one shape a sample
/// must fill: a boolean, a list, a field of several types, an object
/// whose schema names its properties but no type.
#[derive(clap::Parser)]
struct Shaped {
    #[command(subcommand)]
    command: Shapes,
}

#[derive(clap::Subcommand)]
enum Shapes {
    /// Flags one.
    Flag,
    /// Tags one.
    Tag,
    /// Counts one.
    Count,
    /// Nests one.
    Nest,
}

mod shaped {
    use agent_cli_runtime::{
        ROLES,
        operator::{Needs, Operated},
    };
    use schemars::{Schema, SchemaGenerator, json_schema};

    #[derive(schemars::JsonSchema, serde::Deserialize)]
    #[serde(tag = "command", rename_all = "snake_case")]
    #[allow(dead_code)]
    pub enum Request {
        Flag {
            on: bool,
        },
        Tag {
            tags: Vec<String>,
        },
        Count {
            #[schemars(schema_with = "integer_or_string")]
            n: i64,
        },
        Nest {
            #[schemars(schema_with = "untyped_object")]
            inner: Inner,
        },
    }

    #[derive(serde::Deserialize)]
    #[allow(dead_code)]
    pub struct Inner {
        a: i64,
    }

    fn integer_or_string(_: &mut SchemaGenerator) -> Schema {
        json_schema!({ "type": ["integer", "string"] })
    }

    fn untyped_object(_: &mut SchemaGenerator) -> Schema {
        json_schema!({ "properties": { "a": { "type": "integer" } }, "required": ["a"] })
    }

    impl Operated for Request {
        fn needs(&self) -> Needs {
            Needs::read(ROLES[0])
        }

        fn confirm(&mut self) -> Option<String> {
            None
        }
    }
}

#[test]
fn each_command_s_role_is_read_from_a_least_body_of_every_field_shape() {
    use agent_cli_runtime::{operator::needs_of, serve::Scheme};
    let api = Api::new(&<Shaped as clap::CommandFactory>::command(), &[])
        .guarded(&[Scheme::Operator(needs_of::<shaped::Request>)], &[]);
    let document = api.openapi::<shaped::Request, Answer>(&[]);
    for path in ["/flag", "/tag", "/count", "/nest"] {
        let operation = &document["paths"][path]["post"];
        assert_eq!(operation["x-role"], "reader", "{path}: {operation}");
    }
}
