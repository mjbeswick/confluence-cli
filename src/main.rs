mod client;
mod config;

use clap::{Parser, Subcommand};
use serde_json::{json, Value};

/// CLI tool for Atlassian Confluence
#[derive(Parser)]
#[command(name = "confluence", version, about = "CLI tool for Atlassian Confluence")]
struct Cli {
    /// Use a specific configuration profile
    #[arg(long, global = true)]
    profile: Option<String>,

    /// Output raw JSON to stdout (for scripting / piping to jq)
    #[arg(long, global = true)]
    json: bool,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Read a Confluence page by ID or URL
    Read {
        page_id: String,
        #[arg(short, long, default_value = "text")]
        format: String,
    },
    /// Get information about a Confluence page
    Info { page_id: String },
    /// Search for Confluence pages
    Search {
        query: String,
        #[arg(short, long, default_value_t = 10)]
        limit: u32,
        #[arg(long, default_value_t = 0)]
        start: u32,
        /// Pass query as raw CQL instead of text search
        #[arg(long)]
        cql: bool,
    },
    /// List Confluence spaces
    Spaces {
        #[arg(short, long, default_value_t = 500)]
        limit: u32,
        /// Fetch every space, paginating through all results
        #[arg(long)]
        all: bool,
    },
    /// Find a page by title
    Find {
        title: String,
        #[arg(short, long)]
        space: Option<String>,
    },
    /// List child pages and folders of a Confluence page
    Children {
        page_id: String,
        #[arg(short, long)]
        recursive: bool,
        #[arg(long, default_value_t = 10)]
        max_depth: u32,
        #[arg(long, default_value = "pages")]
        r#type: String,
    },
    /// Create a new Confluence page or folder
    Create {
        title: String,
        space_key: String,
        #[arg(short, long)]
        file: Option<String>,
        #[arg(short, long)]
        content: Option<String>,
        #[arg(long, default_value = "storage")]
        format: String,
        #[arg(long, default_value = "page")]
        r#type: String,
    },
    /// Create a new Confluence page or folder as a child of another page
    CreateChild {
        title: String,
        parent_id: String,
        #[arg(short, long)]
        file: Option<String>,
        #[arg(short, long)]
        content: Option<String>,
        #[arg(long, default_value = "storage")]
        format: String,
        #[arg(long, default_value = "page")]
        r#type: String,
    },
    /// Update an existing Confluence page
    Update {
        page_id: String,
        #[arg(short, long)]
        title: Option<String>,
        #[arg(short, long)]
        file: Option<String>,
        #[arg(short, long)]
        content: Option<String>,
        #[arg(long, default_value = "storage")]
        format: String,
    },
    /// Move a page to a new parent location (within same space)
    Move {
        page_id_or_url: String,
        new_parent_id_or_url: String,
        #[arg(short, long)]
        title: Option<String>,
    },
    /// Delete a Confluence page by ID or URL
    Delete {
        page_id_or_url: String,
        #[arg(short, long)]
        yes: bool,
    },
    /// Copy a page and all its children to a new location
    CopyTree {
        source_page_id: String,
        target_parent_id: String,
        new_title: Option<String>,
    },
    /// Convert between content formats locally (no server connection required)
    Convert {
        #[arg(short = 'i', long)]
        input_file: Option<String>,
        #[arg(short = 'o', long)]
        output_file: Option<String>,
        #[arg(long)]
        input_format: Option<String>,
        #[arg(long)]
        output_format: Option<String>,
    },
    /// Initialize Confluence CLI configuration
    Init,
    /// Show usage statistics
    Stats,
}

/// `info`: page metadata. Text output matches the Node CLI; `--json` emits a subset of its fields.
fn run_info(profile_flag: Option<&str>, page_id: &str, json_mode: bool) -> Result<(), String> {
    let profile = config::load_profile(profile_flag)?;
    let client = client::Client::new(&profile)?;
    let id = client::extract_page_id(page_id)?;
    let raw = client.get_content(&id, "space,history,version,ancestors")?;

    let title = raw.get("title").and_then(Value::as_str).unwrap_or("");
    let page_type = raw.get("type").and_then(Value::as_str).unwrap_or("");
    let status = raw.get("status").and_then(Value::as_str).unwrap_or("");
    let space_name = raw.pointer("/space/name").and_then(Value::as_str);
    let space_key = raw.pointer("/space/key").and_then(Value::as_str);
    let version = raw.pointer("/version/number").cloned().unwrap_or(Value::Null);

    if json_mode {
        let out = json!({
            "id": raw.get("id").cloned().unwrap_or(Value::Null),
            "title": title,
            "type": page_type,
            "status": status,
            "spaceKey": space_key,
            "version": version,
        });
        println!("{out}");
        return Ok(());
    }

    println!("Page Information:");
    println!("Title: {title}");
    println!("ID: {}", raw.get("id").map(value_to_string).unwrap_or_default());
    println!("Type: {page_type}");
    println!("Status: {status}");
    if let (Some(name), Some(key)) = (space_name, space_key) {
        println!("Space: {name} ({key})");
    }
    Ok(())
}

/// `read`: page body. Only `storage` and `html` are ported; `text` and `markdown`
/// need the converters and fail explicitly until they are.
fn run_read(profile_flag: Option<&str>, page_id: &str, format: &str, json_mode: bool) -> Result<(), String> {
    if json_mode {
        return Err("--json is not supported by \"read\".".to_string());
    }
    let format = format.trim().to_ascii_lowercase();
    match format.as_str() {
        "storage" | "html" | "text" => {
            let profile = config::load_profile(profile_flag)?;
            let client = client::Client::new(&profile)?;
            let id = client::extract_page_id(page_id)?;
            let body = client.read_storage_body(&id)?;
            if format == "text" {
                // Uses the html2text crate, not Node's html-to-text: output differs in spacing and link/table layout.
                println!("{}", html_to_text(&body));
            } else {
                println!("{body}");
            }
            Ok(())
        }
        "markdown" => Err(
            "read --format markdown is not yet ported to the Rust CLI. Use --format storage, html, or text.".to_string(),
        ),
        other => Err(format!("Invalid format \"{other}\". Valid: html, text, storage, markdown")),
    }
}

/// Render storage HTML as plain text, wrapped at 80 columns (Node used wordwrap 80).
fn html_to_text(html: &str) -> String {
    html2text::from_read_with_decorator(html.as_bytes(), 80, html2text::render::TrivialDecorator::new())
        .unwrap_or_else(|_| html.to_string())
        .trim_end()
        .to_string()
}

fn value_to_string(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

fn main() {
    let cli = Cli::parse();
    let profile = cli.profile.as_deref();
    let result = match &cli.command {
        Command::Info { page_id } => run_info(profile, page_id, cli.json),
        Command::Read { page_id, format } => run_read(profile, page_id, format, cli.json),
        _ => {
            eprintln!("not yet implemented: this Rust port is in progress");
            std::process::exit(2);
        }
    };
    if let Err(message) = result {
        eprintln!("Error: {message}");
        std::process::exit(1);
    }
}
