//! Self-description for agents: `commands` (every command, flag and output schema, generated
//! from the same definitions clap parses) and `schema` (JSON Schemas of the outputs, generated
//! from the output types).

use crate::out::{Fail, line, print_json, schema as schema_name};
use crate::{Cli, Global, cmd};
use clap::{Args, CommandFactory};
use schemars::{JsonSchema, Schema, schema_for};
use serde::Serialize;

/// What each command is, beyond its flags.
pub struct CmdMeta {
    pub name: &'static str,
    pub category: &'static str,
    /// Writes files (supports --dry-run; never overwrites inputs without --in-place).
    pub writes: bool,
    /// Prints one JSON record per page (JSON Lines) rather than one document per file.
    pub streams: bool,
    pub experimental: bool,
    pub outputs: &'static [&'static str],
}

const fn m(name: &'static str, category: &'static str, writes: bool, streams: bool, outputs: &'static [&'static str]) -> CmdMeta {
    CmdMeta { name, category, writes, streams, experimental: false, outputs }
}

pub const META: &[CmdMeta] = &[
    m("info", "inspect", false, false, &["info"]),
    m("standards", "inspect", false, false, &["standards"]),
    m("outline", "inspect", true, false, &["outline", "bookmarks", "write"]),
    m("links", "inspect", false, false, &["links"]),
    m("annotations", "inspect", false, false, &["annotations"]),
    m("forms", "inspect", false, false, &["forms"]),
    m("verify", "inspect", true, false, &["signatures"]),
    m("signatures", "inspect", true, false, &["signatures"]),
    m("form", "transform", true, false, &["write"]),
    m("scripts", "inspect", false, false, &["scripts"]),
    m("script", "transform", true, false, &["write"]),
    m("attachments", "inspect", true, false, &["attachments"]),
    m("media", "inspect", true, false, &["media", "write"]),
    m("fonts", "inspect", false, false, &["fonts"]),
    m("runs", "inspect", false, false, &["runs"]),
    m("blocks", "inspect", false, false, &["blocks"]),
    m("images", "inspect", true, false, &["images"]),
    m("models", "inspect", false, false, &["models"]),
    m("layers", "inspect", false, false, &["layers"]),
    m("destinations", "inspect", false, false, &["destinations"]),
    m("labels", "inspect", false, false, &["labels"]),
    m("text", "text", false, true, &["text"]),
    m("words", "text", false, true, &["words"]),
    m("export", "text", true, false, &["export"]),
    m("chars", "text", false, true, &["chars"]),
    m("search", "text", false, false, &["search"]),
    m("find", "text", false, false, &["find"]),
    m("grep", "text", false, true, &["grep"]),
    m("ocr", "text", false, true, &["ocr"]),
    m("render", "render", true, false, &["render"]),
    m("diff", "render", true, false, &["diff"]),
    m("textdiff", "text", false, false, &["textdiff"]),
    m("split", "transform", true, false, &["write"]),
    m("merge", "transform", true, false, &["write"]),
    m("pages", "transform", true, false, &["write"]),
    m("rotate", "transform", true, false, &["write"]),
    m("crop", "transform", true, false, &["write"]),
    m("resize", "transform", true, false, &["write"]),
    m("nup", "transform", true, false, &["write"]),
    m("booklet", "transform", true, false, &["write"]),
    m("margins", "transform", true, false, &["write"]),
    m("watermarks", "transform", true, false, &["watermarks", "write"]),
    m("header-footer", "transform", true, false, &["write"]),
    m("greyscale", "transform", true, false, &["write"]),
    m("pdfa", "transform", true, false, &["pdfa", "write"]),
    m("compress", "transform", true, false, &["write"]),
    m("optimize", "transform", true, false, &["write"]),
    m("decrypt", "transform", true, false, &["write"]),
    m("repair", "transform", true, false, &["repair"]),
    m("encrypt", "transform", true, false, &["write"]),
    m("metadata", "transform", true, false, &["metadata", "write"]),
    m("layer", "transform", true, false, &["write"]),
    m("attach", "transform", true, false, &["write"]),
    m("dest", "transform", true, false, &["write"]),
    m("page-labels", "transform", true, false, &["write"]),
    m("viewer", "transform", true, false, &["write"]),
    m("transition", "transform", true, false, &["write"]),
    m("stamp", "transform", true, false, &["write"]),
    m("stamp-betaald", "transform", true, false, &["write"]),
    m("number", "transform", true, false, &["write"]),
    m("link", "transform", true, false, &["write"]),
    m("certs", "transform", true, false, &["certificates", "certificate"]),
    m("sign", "transform", true, false, &["write", "certificates", "pkcs11-tokens"]),
    m("annotate", "transform", true, false, &["write"]),
    m("images-to-pdf", "transform", true, false, &["write"]),
    m("create", "transform", true, false, &["write"]),
    m("draw", "transform", true, false, &["write"]),
    m("add-text", "transform", true, false, &["write"]),
    m("add-image", "transform", true, false, &["write"]),
    m("edit-image", "transform", true, false, &["write"]),
    m("edit-text", "transform", true, false, &["write"]),
    m("replace", "transform", true, false, &["write"]),
    m("accessibility-repair", "transform", true, false, &["write"]),
    m("print", "render", true, false, &["write"]),
    m("scan", "transform", true, true, &["scan-event", "scan-devices", "scan-status"]),
    CmdMeta { name: "redact", category: "transform", writes: true, streams: false, experimental: true, outputs: &["write"] },
    m("plugin", "agent", true, false, &["plugin"]),
    m("commands", "agent", false, false, &["commands"]),
    m("schema", "agent", false, false, &[]),
    m("batch", "agent", false, true, &["batch"]),
    m("mcp", "agent", false, false, &[]),
];

pub fn meta(name: &str) -> Option<&'static CmdMeta> {
    META.iter().find(|m| m.name == name)
}

/// The flags through which a command writes files.
const WRITING_ARGS: &[&str] = &["output", "in_place", "extract", "images_dir"];

/// Whether command `c` can write files: its table entry says so, or it takes a flag that does.
/// What MCP's tool hints are made from, so a command missing from [`META`] is never offered as
/// read-only.
pub fn writes(c: &clap::Command) -> bool {
    meta(c.get_name()).is_some_and(|m| m.writes) || c.get_arguments().any(|a| WRITING_ARGS.contains(&a.get_id().as_str()))
}

/// The full versioned schema name for a short name (`diff` -> `reader.diff/2`, others `/1`).
pub fn schema_id(short: &str) -> String {
    match short {
        "diff" => "reader.diff/2".into(),
        _ => schema_name(short),
    }
}

/// The JSON Schema of an output, by short name (`info`) or full name (`reader.info/1`).
pub fn schema_of(name: &str) -> Option<Schema> {
    let short = name.strip_prefix("reader.").unwrap_or(name);
    let short = short.split('/').next().unwrap_or(short);
    Some(match short {
        "info" => schema_for!(cmd::info::Info),
        "standards" => schema_for!(reader_ops::inspect::StandardsReport),
        "outline" => schema_for!(cmd::inspect::OutlineDoc),
        "links" => schema_for!(cmd::inspect::LinksDoc),
        "annotations" => schema_for!(cmd::inspect::AnnotationsDoc),
        "certificate" => schema_for!(cmd::sign::Created),
        "certificates" => schema_for!(cmd::sign::Certificates),
        "pkcs11-tokens" => schema_for!(cmd::sign::Tokens),
        "signatures" => schema_for!(cmd::signatures::SignaturesDoc),
        "forms" => schema_for!(cmd::inspect::FormsDoc),
        "scripts" => schema_for!(cmd::script::ScriptsDoc),
        "attachments" => schema_for!(cmd::inspect::AttachmentsDoc),
        "fonts" => schema_for!(cmd::inspect::FontsDoc),
        "runs" => schema_for!(cmd::inspect::RunsDoc),
        "blocks" => schema_for!(cmd::inspect::BlocksDoc),
        "layers" => schema_for!(cmd::inspect::LayersDoc),
        "destinations" => schema_for!(cmd::inspect::DestinationsDoc),
        "labels" => schema_for!(cmd::inspect::LabelsDoc),
        "images" => schema_for!(cmd::images::ImagesDoc),
        "media" => schema_for!(cmd::media::MediaDoc),
        "models" => schema_for!(cmd::models::ModelsDoc),
        "text" => schema_for!(cmd::text::PageText),
        "words" => schema_for!(cmd::text::PageWords),
        "export" => schema_for!(cmd::export::ExportDoc),
        "chars" => schema_for!(cmd::text::PageChars),
        "search" => schema_for!(cmd::search::SearchResult),
        "find" => schema_for!(cmd::find::FindDoc),
        "grep" => schema_for!(cmd::search::GrepLine),
        "ocr" => schema_for!(cmd::ocr::PageOcr),
        "render" => schema_for!(cmd::render::Rendered),
        "write" => schema_for!(crate::write::WriteReport),
        "repair" => schema_for!(cmd::repair::RepairDoc),
        "plugin" => schema_for!(cmd::plugin::PluginDoc),
        "error" => schema_for!(ErrorSchema),
        "batch" => schema_for!(crate::batch::BatchResult),
        "commands" => schema_for!(CommandsDoc),
        _ => return extra_schema(short, name.split('/').nth(1)),
    })
}

fn extra_schema(short: &str, version: Option<&str>) -> Option<Schema> {
    Some(match short {
        // `diff --json` prints `reader.diff/2`; `--schema 1` the visual diff.
        "diff" if version == Some("1") => schema_for!(cmd::diff::DiffDoc),
        "diff" => schema_for!(cmd::diff::ChangesDoc),
        "textdiff" => schema_for!(cmd::diff::TextdiffDoc),
        "metadata" => schema_for!(cmd::edit::MetadataDoc),
        "watermarks" => schema_for!(cmd::p1::WatermarkDoc),
        "pdfa" => schema_for!(cmd::p1::PdfaDoc),
        "bookmarks" => schema_for!(cmd::outline::BookmarksDoc),
        "scan-event" => schema_for!(cmd::scan::ScanEvent),
        "scan-devices" => schema_for!(cmd::scan::DevicesDoc),
        "scan-status" => schema_for!(cmd::scan::StatusDoc),
        _ => return None,
    })
}

/// Every schema name the CLI emits.
pub const SCHEMAS: &[&str] = &[
    "info", "standards", "outline", "links", "annotations", "forms", "scripts", "attachments", "media", "fonts", "runs", "blocks", "layers", "destinations", "labels", "images", "models", "text", "export", "words", "chars", "search", "find", "grep", "ocr", "render", "diff",
    "textdiff", "write", "certificate", "certificates", "pkcs11-tokens", "signatures", "repair", "metadata", "bookmarks", "watermarks", "pdfa", "scan-event", "scan-devices", "scan-status", "plugin", "batch", "commands", "error",
];

/// `reader.error/1`, on stderr.
#[derive(Serialize, JsonSchema)]
#[allow(dead_code)]
struct ErrorSchema {
    schema: String,
    error: ErrorBody,
}

#[derive(Serialize, JsonSchema)]
#[allow(dead_code)]
struct ErrorBody {
    /// Stable code: `invalid_argument`, `page_out_of_range`, `io`, `invalid_pdf`, `truncated`, `encrypted`, `render_failed`, `unsupported`, `cancelled`, `would_overwrite_input`, `write_failed`; from `mcp`, `outside_root`, `output_too_large`, `busy`, `internal`.
    code: String,
    message: String,
    /// What to do instead, when there is something to say.
    hint: Option<String>,
    /// The input the error is about, in a many-file run.
    file: Option<String>,
}

#[derive(Serialize, JsonSchema)]
struct ArgDoc {
    name: String,
    /// `positional`, `option` (takes a value) or `flag`.
    kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    long: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    short: Option<char>,
    #[serde(skip_serializing_if = "Option::is_none")]
    value_name: Option<String>,
    help: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    required: bool,
    /// Takes several values (repeat the flag or comma-separate where noted).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    multiple: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    default: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    choices: Vec<String>,
    /// Accepted by every command (before or after the command name).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    global: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    env: Option<String>,
}

#[derive(Serialize, JsonSchema)]
struct CommandDoc {
    name: String,
    about: String,
    category: &'static str,
    writes: bool,
    streams: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    experimental: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    aliases: Vec<String>,
    /// Schemas of what it prints with --json.
    outputs: Vec<String>,
    args: Vec<ArgDoc>,
}

#[derive(Serialize, JsonSchema)]
struct ExitDoc {
    exit: u8,
    codes: Vec<&'static str>,
    meaning: &'static str,
}

/// `reader.commands/1`
#[derive(Serialize, JsonSchema)]
pub struct CommandsDoc {
    schema: String,
    name: String,
    version: String,
    commands: Vec<CommandDoc>,
    exit_codes: Vec<ExitDoc>,
}

fn arg_doc(a: &clap::Arg) -> ArgDoc {
    let positional = a.is_positional();
    let takes = a.get_action().takes_values();
    let multiple = matches!(a.get_action(), clap::ArgAction::Append) || a.get_num_args().is_some_and(|n| n.max_values() > 1) || a.get_value_delimiter().is_some();
    let defaults: Vec<String> = a.get_default_values().iter().map(|v| v.to_string_lossy().into_owned()).collect();
    ArgDoc {
        name: a.get_id().to_string(),
        kind: if positional { "positional" } else if takes { "option" } else { "flag" },
        long: a.get_long().map(String::from),
        short: a.get_short(),
        value_name: a.get_value_names().and_then(|v| v.first()).map(|s| s.to_string()),
        help: a.get_help().map(|h| h.to_string()).unwrap_or_default(),
        required: a.is_required_set(),
        multiple,
        default: (!defaults.is_empty() && takes).then(|| defaults.join(",")),
        choices: if takes { a.get_possible_values().iter().filter(|v| !v.is_hide_set()).map(|v| v.get_name().to_string()).collect() } else { vec![] },
        global: a.is_global_set(),
        env: a.get_env().map(|e| e.to_string_lossy().into_owned()),
    }
}

pub fn commands_doc() -> CommandsDoc {
    let mut root = Cli::command();
    root.build();
    let commands = root
        .get_subcommands()
        .filter(|c| c.get_name() != "help")
        .map(|c| {
            let me = meta(c.get_name());
            CommandDoc {
                name: c.get_name().to_string(),
                about: c.get_about().map(|s| s.to_string()).unwrap_or_default(),
                category: me.map_or("other", |m| m.category),
                writes: writes(c),
                streams: me.is_some_and(|m| m.streams),
                experimental: me.is_some_and(|m| m.experimental),
                aliases: c.get_visible_aliases().map(String::from).collect(),
                outputs: me.map(|m| m.outputs.iter().map(|o| schema_id(o)).collect()).unwrap_or_default(),
                args: c.get_arguments().filter(|a| !matches!(a.get_id().as_str(), "help" | "version") && !a.is_hide_set()).map(arg_doc).collect(),
            }
        })
        .collect();
    CommandsDoc {
        schema: schema_name("commands"),
        name: root.get_name().to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        commands,
        exit_codes: vec![
            ExitDoc { exit: 0, codes: vec![], meaning: "success (also when stdout's reader goes away, as with | head)" },
            ExitDoc { exit: 1, codes: vec!["no_match", "different", "validation_failed", "verification_failed"], meaning: "no grep match, differences found, a form value rejected, or signature verification failed or unsupported" },
            ExitDoc { exit: 2, codes: vec!["invalid_argument", "page_out_of_range", "would_overwrite_input", "outside_root", "certificate"], meaning: "bad arguments or signing identity" },
            ExitDoc { exit: 3, codes: vec!["io"], meaning: "reading or writing a file failed" },
            ExitDoc { exit: 4, codes: vec!["invalid_pdf", "truncated"], meaning: "not a PDF the engine can read, or one cut short before any of its pages" },
            ExitDoc { exit: 5, codes: vec!["encrypted"], meaning: "PDF password missing or wrong, or signing an encrypted PDF" },
            ExitDoc { exit: 6, codes: vec!["render_failed", "unsupported", "cancelled", "write_failed", "output_too_large", "busy", "internal"], meaning: "the operation failed" },
            ExitDoc { exit: 7, codes: vec!["scanner_not_found", "scanner_busy", "scanner_offline", "no_paper", "paper_jam", "double_feed", "cover_open", "scanner_error", "no_pages"], meaning: "the scanner isn't there, is in use, or needs the person at it" },
        ],
    }
}

#[derive(Args, Debug)]
pub struct CommandsArgs {}

pub fn commands(_: &CommandsArgs, g: &Global) -> Result<(), Fail> {
    let doc = commands_doc();
    if g.json {
        return print_json(&doc);
    }
    let mut cat = "";
    for c in &doc.commands {
        if c.category != cat {
            cat = c.category;
            line(format!("{cat}:"))?;
        }
        line(format!("  {:<14} {}{}", c.name, if c.experimental { "[experimental] " } else { "" }, c.about))?;
    }
    Ok(())
}

#[derive(Args, Debug)]
pub struct SchemaArgs {
    /// A command (`info`) or schema name (`reader.info/1`). Omit with --all.
    pub name: Option<String>,
    /// Every schema, as one object keyed by schema name.
    #[arg(long, conflicts_with = "name")]
    pub all: bool,
}

pub fn schema(a: &SchemaArgs, _g: &Global) -> Result<(), Fail> {
    if a.all {
        let mut m = serde_json::Map::new();
        for s in SCHEMAS {
            if let Some(sc) = schema_of(s) {
                m.insert(schema_id(s), serde_json::to_value(sc).unwrap_or_default());
            }
        }
        return print_json(&m);
    }
    let name = a.name.as_deref().ok_or_else(|| Fail::usage("name a command or schema, or pass --all"))?;
    // A command name maps to its outputs.
    if let Some(me) = meta(name)
        && !me.outputs.is_empty()
    {
        if me.outputs.len() == 1 {
            return print_json(&schema_of(me.outputs[0]).expect("registered"));
        }
        let mut m = serde_json::Map::new();
        for o in me.outputs {
            m.insert(schema_id(o), serde_json::to_value(schema_of(o).expect("registered")).unwrap_or_default());
        }
        return print_json(&m);
    }
    match schema_of(name) {
        Some(s) => print_json(&s),
        None => Err(Fail::usage(format!("no schema called `{name}`")).hint(format!("schemas: {}", SCHEMAS.join(", ")))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every command is in the table, and one that takes a writing flag says it writes (MCP's
    /// tool hints come from it: the security audit's H-7).
    #[test]
    fn every_command_says_whether_it_writes() {
        let mut root = Cli::command();
        root.build();
        for c in root.get_subcommands().filter(|c| c.get_name() != "help") {
            let me = meta(c.get_name()).unwrap_or_else(|| panic!("{} is missing from META", c.get_name()));
            let flags = c.get_arguments().any(|a| WRITING_ARGS.contains(&a.get_id().as_str()));
            assert!(!flags || me.writes, "{} takes a writing flag but META says it doesn't write", c.get_name());
        }
    }
}
