use clap::{Parser, Subcommand};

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

fn main() {
    // Each command is a placeholder until its Node counterpart is ported.
    let _cli = Cli::parse();
    eprintln!("not yet implemented: this Rust port is in progress");
    std::process::exit(2);
}
