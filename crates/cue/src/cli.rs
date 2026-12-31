use crate::list::Filter;
use clap::{Parser, Subcommand};

fn parse_frontmatter_field(s: &str) -> Result<(String, String), String> {
    let (k, v) = s
        .split_once('=')
        .ok_or_else(|| format!("Expected key=value, got '{}'", s))?;
    if k.is_empty() {
        return Err(format!("Frontmatter key cannot be empty in '{}'", s));
    }
    Ok((k.to_string(), v.to_string()))
}

#[derive(Parser)]
#[command(author, version, about, long_about = None)]
pub struct Cli {
    /// Run as if started in <PATH> instead of the current directory.
    /// Mirrors the git -C convention.
    #[arg(short = 'C', long = "dir", value_name = "PATH", global = true)]
    pub dir: Option<std::path::PathBuf>,

    /// Root of the central cue store; overrides $CUE_STORE
    #[arg(long, value_name = "PATH", global = true)]
    pub store: Option<std::path::PathBuf>,

    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Print the active context
    Status {
        /// Set context by slug or <org>/<repo>/<slug> address; overrides $CUE_CONTEXT
        #[arg(long)]
        context: Option<String>,
        /// Output structured JSON instead of human-readable text
        #[arg(long)]
        json: bool,
    },
    /// Add a new artifact
    #[command(arg_required_else_help = true)]
    Add {
        /// Name of the artifact file
        filename: String,
        /// Initial content for the file (use "-" to read from stdin)
        #[arg(conflicts_with_all = &["file", "clipboard"])]
        content: Option<String>,
        /// Read content from a file (recommended for AI agents to avoid escaping)
        #[arg(long = "file", conflicts_with_all = &["content", "clipboard"])]
        file: Option<String>,
        /// Read content from system clipboard
        #[arg(short = 'c', long = "clipboard", conflicts_with_all = &["content", "file"])]
        clipboard: bool,
        /// Frontmatter fields (repeatable, KEY=VALUE): parent and refs stay
        /// top level, every other key is written under metadata
        #[arg(short = 'f', long = "frontmatter", value_name = "KEY=VALUE", value_parser = parse_frontmatter_field)]
        frontmatter: Vec<(String, String)>,
        /// Type of artifact
        #[arg(
            short = 't',
            long = "type",
            default_value = "spec",
            value_parser = ["task", "spec", "plan", "note", "trace", "bin", "review", "tmp"]
        )]
        cue_type: String,
        /// Set context by slug or <org>/<repo>/<slug> address; overrides $CUE_CONTEXT
        #[arg(long)]
        context: Option<String>,
        /// Overwrite existing file
        #[arg(long)]
        force: bool,
    },

    /// List artifacts for a scope
    List {
        /// Narrow to one context, by slug or <org>/<repo>/<slug> address
        #[arg(long)]
        context: Option<String>,
        /// Query repo, store, a configured name, or an <org>/<repo> scope
        /// (defaults to config, then repo)
        #[arg(long, value_name = "SCOPE", conflicts_with = "context")]
        scope: Option<String>,
        /// Keep only contexts in the subtree under this context (slug or
        /// <org>/<repo>/<slug>), searched store-wide
        #[arg(long, value_name = "SELECTOR", conflicts_with = "context")]
        root: Option<String>,
        /// Ignore $CUE_ROOT for this command
        #[arg(long, conflicts_with = "root")]
        no_root: bool,
        /// Include archived contexts in a scope listing
        #[arg(long)]
        archived: bool,
        /// Filter by artifact type; repeat to match any selected type
        #[arg(
            short = 't',
            long = "type",
            value_parser = ["task", "spec", "plan", "note", "trace", "bin", "review", "tmp"]
        )]
        cue_types: Vec<String>,
        /// Output as JSON
        #[arg(short = 'j', long)]
        json: bool,
        /// Parse and include YAML frontmatter in output (implies --json)
        #[arg(long)]
        frontmatter: bool,
        /// Filter by frontmatter field (repeatable, ANDed)
        ///
        /// Syntax: KEY[OP]VALUE where OP is =, !=, or ~= (substring match).
        /// Dot notation is supported for nested keys: metadata.status=done
        ///
        /// Examples:
        ///   --filter metadata.status=open
        ///   --filter "metadata.status!=complete"
        ///   --filter "metadata.description~=report"
        ///   --filter metadata.status=open --filter metadata.priority=high
        #[arg(long = "filter", value_name = "EXPR", verbatim_doc_comment)]
        filters: Vec<Filter>,
        /// Leave out each context matching EXPR, with its whole subtree,
        /// under an active root (repeatable, ORed; the root itself is
        /// never left out). Same syntax as --filter. Matching ignores
        /// archival. Requires --root or $CUE_ROOT.
        ///
        /// Example:
        ///   --stop-at metadata.kind=project
        #[arg(long = "stop-at", value_name = "EXPR", verbatim_doc_comment)]
        stop_at: Vec<Filter>,
    },
    /// Render artifacts as framed blocks for injection into a session
    Render {
        /// Artifact paths; use "-" to read newline-delimited paths from stdin
        #[arg(value_name = "ENTRY")]
        entries: Vec<String>,
        /// Set context by slug or <org>/<repo>/<slug> address; overrides $CUE_CONTEXT
        #[arg(long)]
        context: Option<String>,
    },
    /// Manage project log (add entries)
    Log {
        #[command(subcommand)]
        command: LogCommands,
    },
    /// Manage branch-specific AI agent context
    Context {
        #[command(subcommand)]
        command: ContextCommands,
    },
    /// Change parent, refs or metadata of a task, plan, note, spec or context
    #[command(arg_required_else_help = true)]
    Update(UpdateArgs),
    /// Delete an artifact nothing links to
    #[command(arg_required_else_help = true)]
    Delete {
        /// Canonical artifact address: <org>/<repo>/<context>/<type>/<name>
        address: String,
        /// Show what would be deleted without deleting
        #[arg(long)]
        dry_run: bool,
        /// Output as JSON
        #[arg(long)]
        json: bool,
    },
    /// Move a context or artifact, rewriting references to it
    #[command(arg_required_else_help = true)]
    Move {
        /// Canonical address to move: a context or an artifact
        old: String,
        /// Canonical address to move it to, of the same shape
        new: String,
        /// Show what would change without writing
        #[arg(long)]
        dry_run: bool,
        /// Output as JSON
        #[arg(long)]
        json: bool,
    },
}

#[derive(clap::Args)]
pub struct UpdateArgs {
    /// Canonical address: <org>/<repo>/<context> or
    /// <org>/<repo>/<context>/<type>/<name>
    pub address: String,
    /// Set the parent: a canonical address
    #[arg(long)]
    pub parent: Option<String>,
    /// Remove the parent
    #[arg(long, conflicts_with = "parent")]
    pub no_parent: bool,
    /// Add a ref, keeping the others (repeatable)
    #[arg(long, value_name = "ADDRESS")]
    pub add_ref: Vec<String>,
    /// Remove a ref, keeping the others (repeatable)
    #[arg(long, value_name = "ADDRESS")]
    pub remove_ref: Vec<String>,
    /// Replace all refs with these (repeatable)
    #[arg(long, value_name = "ADDRESS")]
    pub set_refs: Vec<String>,
    /// Remove all refs
    #[arg(long)]
    pub clear_refs: bool,
    /// Set a metadata key to a string value (repeatable, KEY=VALUE)
    #[arg(long = "set", value_name = "KEY=VALUE", value_parser = parse_frontmatter_field)]
    pub set: Vec<(String, String)>,
    /// Remove a metadata key (repeatable)
    #[arg(long = "unset", value_name = "KEY")]
    pub unset: Vec<String>,
    /// Report the changes without writing them
    #[arg(long)]
    pub dry_run: bool,
    /// Output structured JSON
    #[arg(long)]
    pub json: bool,
}

#[derive(Subcommand)]
pub enum ContextCommands {
    /// Create a context in the repository's central store
    Create {
        /// Immutable context slug
        name: String,
        /// Canonical address of the parent context
        #[arg(long)]
        parent: Option<String>,
        /// Set a metadata key to a string value (repeatable, KEY=VALUE)
        #[arg(long = "set", value_name = "KEY=VALUE", value_parser = parse_frontmatter_field)]
        set: Vec<(String, String)>,
        /// Ignore $CUE_ROOT: create without a parent unless --parent is given
        #[arg(long)]
        no_root: bool,
        /// Canonical address of a related context or artifact
        #[arg(long = "ref")]
        refs: Vec<String>,
    },
    /// List contexts in the current repository scope, or in every scope
    List {
        /// Output structured JSON instead of canonical addresses
        #[arg(long)]
        json: bool,
        /// List only the pinned working set
        #[arg(long)]
        pinned: bool,
        /// Include archived contexts, which are otherwise left out
        #[arg(long)]
        archived: bool,
        /// Query repo, store, or a configured name (defaults to config, then repo)
        #[arg(long, value_name = "SCOPE")]
        scope: Option<String>,
        /// Keep only the subtree under this context (slug or
        /// <org>/<repo>/<slug>), searched store-wide
        #[arg(long, value_name = "SELECTOR")]
        root: Option<String>,
        /// Ignore $CUE_ROOT for this command
        #[arg(long, conflicts_with = "root")]
        no_root: bool,
        /// Order by latest log activity instead of canonical address
        #[arg(long, value_enum)]
        sort: Option<ContextSort>,
        /// Filter by context metadata field (repeatable, ANDed)
        ///
        /// Syntax: KEY[OP]VALUE where OP is =, !=, or ~= (substring match).
        /// KEY names a context.md frontmatter field, with dot notation for
        /// nested keys. Filtering is applied before --sort and --limit.
        ///
        /// Examples:
        ///   --filter "metadata.description~=release"
        ///   --filter parent=acme/widgets/program
        #[arg(long = "filter", value_name = "EXPR", verbatim_doc_comment)]
        filters: Vec<Filter>,
        /// Leave out each context matching EXPR, with its whole subtree,
        /// under an active root (repeatable, ORed; the root itself is
        /// never left out). Same syntax as --filter. Matching ignores
        /// archival. Requires --root or $CUE_ROOT.
        ///
        /// Example:
        ///   --stop-at metadata.kind=project
        #[arg(long = "stop-at", value_name = "EXPR", verbatim_doc_comment)]
        stop_at: Vec<Filter>,
        /// Keep only the first N contexts of the resulting order
        #[arg(long, value_name = "N")]
        limit: Option<usize>,
    },
    /// Show contexts as a tree built from their parent edges
    Tree {
        /// Output nested JSON: { roots: [node], diagnostics: [...] }
        #[arg(long)]
        json: bool,
        /// Build the tree from the pinned working set only
        #[arg(long)]
        pinned: bool,
        /// Include archived contexts, which are otherwise left out
        #[arg(long)]
        archived: bool,
        /// Query repo, store, or a configured name (defaults to config, then repo)
        #[arg(long, value_name = "SCOPE")]
        scope: Option<String>,
        /// Show only the subtree under this context (slug or <org>/<repo>/<slug>)
        #[arg(long, value_name = "SELECTOR")]
        root: Option<String>,
        /// Ignore $CUE_ROOT for this command
        #[arg(long, conflicts_with = "root")]
        no_root: bool,
        /// Order roots and siblings by the newest log activity in their subtree
        #[arg(long, value_enum)]
        sort: Option<ContextSort>,
        /// Filter by context metadata field (repeatable, ANDed), as context list
        #[arg(long = "filter", value_name = "EXPR")]
        filters: Vec<Filter>,
        /// Leave out each context matching EXPR, with its whole subtree,
        /// under an active root (repeatable, ORed; the root itself is
        /// never left out). Same syntax as --filter. Matching ignores
        /// archival. Requires --root or $CUE_ROOT.
        ///
        /// Example:
        ///   --stop-at metadata.kind=project
        #[arg(long = "stop-at", value_name = "EXPR", verbatim_doc_comment)]
        stop_at: Vec<Filter>,
    },
    /// Add a context to the operator's working set
    Pin {
        /// Context slug in the current repository scope, or a full
        /// '<org>/<repo>/<slug>' address
        context: String,
    },
    /// Remove a context from the operator's working set
    Unpin {
        /// Context slug in the current repository scope, or a full
        /// '<org>/<repo>/<slug>' address
        context: String,
    },
    /// List the pinned contexts in the operator's working set
    Pins {
        /// Query repo, store, or a configured name (defaults to config, then repo)
        #[arg(long, value_name = "SCOPE")]
        scope: Option<String>,
    },
    /// Associate a context with a Git branch
    Switch {
        /// Context slug to associate with the branch
        slug: String,
        /// Branch to configure; defaults to the current branch
        #[arg(long)]
        branch: Option<String>,
    },
    /// Mark contexts archived, leaving them out of listings by default
    Archive {
        /// Context slugs in the current repository scope, or full
        /// '<org>/<repo>/<slug>' addresses
        #[arg(required = true)]
        contexts: Vec<String>,
    },
    /// Clear the archived mark from contexts
    Unarchive {
        /// Context slugs in the current repository scope, or full
        /// '<org>/<repo>/<slug>' addresses
        #[arg(required = true)]
        contexts: Vec<String>,
    },
    /// Remove a context association from a Git branch
    Unset {
        /// Branch to configure; defaults to the current branch
        #[arg(long)]
        branch: Option<String>,
    },
}

/// The orderings a context listing can be asked for, beyond the canonical
/// address order it uses when no ordering is requested.
///
/// Recency is the only member: it is the one ordering that cannot be derived
/// from what a listing already reads, because it reads each context's log.
#[derive(Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum ContextSort {
    /// Newest log entry first; contexts with no log entry last
    Recency,
}

#[derive(Subcommand)]
pub enum LogCommands {
    /// Add a new log entry
    Add {
        /// Entry title (required unless --file is used)
        #[arg(long)]
        title: Option<String>,
        /// Canonical address of a trace artifact in this context
        #[arg(long)]
        trace: Option<String>,
        /// Findings (can be repeated)
        #[arg(long)]
        found: Vec<String>,
        /// Decisions (can be repeated)
        #[arg(long)]
        decided: Vec<String>,
        /// Open questions (can be repeated)
        #[arg(long)]
        open: Vec<String>,
        /// Read entry data from a JSON file
        #[arg(long, conflicts_with_all = &["title", "trace", "found", "decided", "open"])]
        file: Option<String>,
        /// Set context by slug or <org>/<repo>/<slug> address; overrides $CUE_CONTEXT
        #[arg(long)]
        context: Option<String>,
    },
    /// List log entries
    List {
        /// Narrow to one context, by slug or <org>/<repo>/<slug> address
        #[arg(long)]
        context: Option<String>,
        /// Output format
        #[arg(long, value_enum, default_value = "json")]
        format: LogFormat,
        /// Keep only the newest N entries
        #[arg(long, value_name = "N")]
        limit: Option<usize>,
    },
}

#[derive(Clone, Copy, clap::ValueEnum)]
pub enum LogFormat {
    Json,
    Md,
}
