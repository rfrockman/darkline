//! The command-line interface: a module per command in `cmd/`; JSON output names its schema (`out.rs`).

mod batch;
// The product's ids, from the one place they are spelled: the log folder and the OCR cache are
// named after the app's id. About's links and maker aren't the CLI's.
#[path = "../../desktop/src/brand.rs"]
#[allow(dead_code)]
mod brand;
mod cmd;
mod confine;
mod input;
mod mcp;
mod meta;
mod out;
mod secret;
mod write;

use clap::{Args, Parser, Subcommand};
use out::Fail;
use std::process::ExitCode;

/// Read, inspect, render, search, extract and rewrite PDFs. Every command takes `--json` for
/// stable, versioned output (`schema CMD` prints its JSON Schema); errors exit non-zero with a
/// machine-readable code and a hint. `commands --json` describes every command for tool discovery.
#[derive(Parser)]
#[command(name = env!("CARGO_BIN_NAME"), version, about, long_about = None, propagate_version = true, max_term_width = 110)]
pub struct Cli {
    #[command(flatten)]
    pub global: Global,
    #[command(subcommand)]
    pub command: Command,
}

/// Flags every command takes, before or after its name.
#[derive(Args, Clone, Debug, Default)]
pub struct Global {
    /// Machine output on stdout: JSON (one document per input, JSON Lines per page where a command streams pages).
    #[arg(long, global = true)]
    pub json: bool,
    /// Print only results and errors: no notes or warnings on stderr.
    #[arg(short, long, global = true)]
    pub quiet: bool,
    /// Worker threads for per-page and per-file work (0: one per core).
    #[arg(long, global = true, default_value_t = 0, value_name = "N")]
    pub threads: usize,
}

#[derive(Subcommand)]
pub enum Command {
    // Inspect
    /// Page count, sizes, metadata, security, counts of fonts, images, annotations, fields, attachments, layers; per page what it is made of.
    Info(cmd::info::InfoArgs),
    /// The outline (bookmarks) as a tree, with target pages and actions.
    Outline(cmd::inspect::OutlineArgs),
    /// Links per page: area, target page or URI, and the text under the link.
    Links(cmd::inspect::LinksArgs),
    /// Annotations per page: type, area, contents, author, colour, quads, and the raw dictionary.
    Annotations(cmd::inspect::AnnotationsArgs),
    /// Form fields: name, type, value, options, flags, and where each widget sits (use `form` to add, fill, edit, delete or flatten).
    Forms(cmd::inspect::FormsArgs),
    /// Verify each signed revision. Exit 1 for unsigned PDFs or any invalid, unsupported or untrusted signature.
    Verify(cmd::signatures::SignaturesArgs),
    /// Inspect signed revisions. Accepts unsigned PDFs and checks signer trust only when verification roots are supplied.
    Signatures(cmd::signatures::SignaturesArgs),
    /// Author, fill, edit, delete and flatten form fields (use `forms` to inspect and list them).
    Form(cmd::form::FormArgs),
    /// The JavaScript a document carries, read statically: never run.
    Scripts(cmd::script::ScriptsArgs),
    /// Author scripts: document-level names, page open and close, field and button actions, and the calculation order.
    Script(cmd::script::ScriptArgs),
    /// Embedded files: list them, or extract them with --extract DIR.
    Attachments(cmd::inspect::AttachmentsArgs),
    /// Media annotations (videos, sounds and rich media): page, kind, clip and size; extract them with --extract.
    Media(cmd::media::MediaArgs),
    /// Fonts: name, type, embedding, encoding, ToUnicode, and the pages using each.
    Fonts(cmd::inspect::FontsArgs),
    /// Text runs per page, numbered 1-based in this order as edit-text names them: text, box, font, size, and why a run can't be edited.
    Runs(cmd::inspect::RunsArgs),
    /// Blocks of page text as edits take them: paragraphs to reflow (how they're set), or why a block is edited a line at a time.
    Blocks(cmd::inspect::BlocksArgs),
    /// Images with placement boxes and effective DPI, each page's placements in the order edit-image numbers them (1-based); --extract DIR saves them (original encoding or PNG).
    Images(cmd::images::ImagesArgs),
    /// 3D models (annotations with /Subtype /3D): format, place, rect, views and activation; --decode adds meshes, vertices, triangles, nodes, materials, textures and bounds.
    #[command(visible_alias = "3d")]
    Models(cmd::models::ModelsArgs),
    /// Optional content groups (layers): name, default visibility, lock, print and export state, order, pages, radio groups; and the default configuration's base state and order tree.
    Layers(cmd::inspect::LayersArgs),
    /// Named destinations: name, target page, fit and top.
    Destinations(cmd::inspect::DestinationsArgs),
    /// Page labels: the ranges, and every page's rendered label.
    Labels(cmd::inspect::LabelsArgs),
    /// Standards conformance claims and accessibility checks: rule codes, pass/fail/warn/review counts, page instances.
    Standards(cmd::standards::StandardsArgs),
    // Text
    /// Text per page: plain, Markdown, JSON (lines and words with boxes) or hOCR; --layout keeps the page's columns.
    Text(cmd::text::TextArgs),
    /// Words with boxes, per page.
    Words(cmd::text::WordsArgs),
    /// The document as Markdown (headings, lists, code, tables, figures, footnotes) or plain text, with a report.
    Export(cmd::export::ExportArgs),
    /// Characters with quads and font sizes, per page.
    Chars(cmd::text::CharsArgs),
    /// Find text in one PDF (literal or --regex); hits with page, context and highlight rectangles.
    Search(cmd::search::SearchArgs),
    /// Count and name the matches of text, or of a kind of text (email, phone, iban, card, date, url, each checked): per page, with ids to act on and, if asked, their text.
    Find(cmd::find::FindArgs),
    /// Search many PDFs at once (literal or regex), grep-style FILE:PAGE:LINE output.
    Grep(cmd::search::GrepArgs),
    /// Recognise text in scanned pages and images: words with quads and confidence.
    Ocr(cmd::ocr::OcrArgs),
    // Render
    /// Render pages or a region to PNG or JPEG: scale, DPI or size, background, thumbnails, contact sheets, and layers turned on or off for this render. `render FILE.pdf out.png` takes a trailing image path as -o.
    Render(cmd::render::RenderArgs),
    /// The print-ready PDF a print job sends: chosen pages, annotations by their Print flag, form values drawn, laid out on paper or as images.
    Print(cmd::print::PrintArgs),
    /// Compare two PDFs. With --json, the change list: text aligned across the whole documents, words, moved blocks, whole pages, pixels of pages with little text, form values (and annotations). Without it, or with --schema 1, the visual diff: changed regions per page as boxes, and diff images.
    Diff(cmd::diff::DiffArgs),
    /// Text diff of two PDFs, page by page.
    Textdiff(cmd::diff::TextdiffArgs),
    /// List signing identities or create a local test certificate and private key.
    Certs(cmd::sign::CertsArgs),
    /// Sign an incremental copy of an unencrypted PDF with a certificate, or list the available identities.
    Sign(cmd::sign::SignArgs),
    // Transform
    /// Split into several PDFs: every N pages, at given pages, or by ranges.
    Split(cmd::edit::SplitArgs),
    /// Join PDFs (or page ranges of them) into one.
    Merge(cmd::edit::MergeArgs),
    /// Select, reorder, delete, duplicate and rotate pages.
    Pages(cmd::edit::PagesArgs),
    /// Rotate pages by a multiple of 90 degrees.
    Rotate(cmd::edit::RotateArgs),
    /// Set the visible area of pages: a box, margins, or the content's bounds (--auto).
    Crop(cmd::edit::CropArgs),
    /// Put pages on other paper (a4, letter, WxH): content scaled to fit, or kept at its size and centred.
    Resize(cmd::edit::ResizeArgs),
    /// Impose pages N-up on new sheets (2, 4, 6, 9 or 16 a side), keeping vectors and text.
    Nup(cmd::p1::NupArgs),
    /// Impose pages as a saddle-stitch booklet, two pages a side in booklet order.
    Booklet(cmd::p1::BookletArgs),
    /// Expand page boxes by margins, adding blank space around the content.
    Margins(cmd::p1::MarginsArgs),
    /// Find structured watermarks and stamps, or remove them by id or all at once.
    Watermarks(cmd::p1::WatermarksArgs),
    /// Write headers and footers on pages, with {page}, {pages}, {date} and {title} macros.
    HeaderFooter(cmd::p1::HeaderFooterArgs),
    /// Convert pages to greyscale, optionally keeping markup in colour.
    Greyscale(cmd::p1::GreyscaleArgs),
    /// Check PDF/A-2b preflight, or write a PDF/A-2b archival copy.
    Pdfa(cmd::p1::PdfaArgs),
    /// Make the file smaller: recompress streams and images, drop duplicates and unused objects; reports savings.
    Compress(cmd::edit::CompressArgs),
    /// Compress losslessly, as compress does without --images; --linearize writes a fast web view.
    Optimize(cmd::edit::OptimizeArgs),
    /// Remove encryption (needs the password).
    Decrypt(cmd::edit::DecryptArgs),
    /// What a damaged file needed repairing (rebuilt cross-reference table, wrong stream lengths, page tree, unreadable object streams) and a whole new file written from the repaired reading. `--check` only reports, and exits 1 when there was damage.
    Repair(cmd::repair::RepairArgs),
    /// Encrypt with AES-256, with a user and owner password and permissions.
    Encrypt(cmd::edit::EncryptArgs),
    /// Read or change document metadata (title, author, dates...).
    Metadata(cmd::edit::MetadataArgs),
    /// Layers (optional content groups): add, change, remove, or put a page's content in one.
    Layer(cmd::document::LayerArgs),
    /// Embedded files: embed one in the document or as a page's paperclip, or remove one.
    Attach(cmd::document::AttachArgs),
    /// Named destinations: add one, or remove them.
    Dest(cmd::document::DestArgs),
    /// Page labels: number pages with a style, a prefix and a starting number.
    PageLabels(cmd::document::PageLabelsArgs),
    /// The opening view: open action, page mode and layout, and viewer preferences.
    Viewer(cmd::document::ViewerArgs),
    /// Set how long pages stay up in a presentation and the effect that plays into them, or clear both.
    Transition(cmd::transition::TransitionArgs),
    /// Stamp text on pages (watermark, header, footer) with position, size, colour, opacity, rotation.
    #[command(visible_alias = "watermark")]
    Stamp(cmd::stamp::StampArgs),
    /// Bake the centered, 18-degree semi-transparent red "BETAALD" invoice stamp into every page's content stream.
    StampBetaald(cmd::stamp::StampBetaaldArgs),
    /// Add, edit and delete links: a URI, a page here, a named destination, another file, or a named action.
    Link(cmd::annotate::LinkArgs),
    /// Add, edit and delete annotation marks: highlight, underline, strike, squiggly, note, ink, shapes, lines, polygons, carets and text boxes.
    Annotate(cmd::annotate::AnnotateArgs),
    /// Number pages: page numbers or Bates numbers, with prefix, start and position.
    Number(cmd::stamp::NumberArgs),
    /// Make a PDF from images (JPEG embedded as is, PNG lossless), one per page.
    ImagesToPdf(cmd::edit::ImagesToPdfArgs),
    /// Create a brand-new PDF from scratch, its pages blank (a size, a count), to draw and write on.
    Create(cmd::create::CreateArgs),
    /// Draw shapes on a page: rectangles (rounded), lines, ellipses, polygons, polylines and paths, filled and stroked.
    Draw(cmd::draw::DrawArgs),
    /// Set text on a page in a standard font, a font file (TTF/OTF) or a system family, in a box or at a point.
    AddText(cmd::draw::AddTextArgs),
    /// Place an image (JPEG or PNG) on a page: a box, turned, faded, beneath or over the page.
    AddImage(cmd::draw::AddImageArgs),
    /// Move, resize (--to), replace (--replace) or remove (--remove) an image a page draws, given by page and its place among the page's images, numbered 1-based as images lists them.
    EditImage(cmd::edit::EditImageArgs),
    /// Change a run of page text where it stands, given by page and its 1-based place among the page's runs (-r) or by its exact text (--match, with --occurrence or --all when several runs say it): kept glyphs as they were, what its font lacks set down the font chain, which the report says. With --block, set a block of text anew as a paragraph (lines broken one at a time, as the block's lines are spaced and aligned). With --font or --font-file, set the run in that face at its size and place.
    EditText(cmd::edit::EditTextArgs),
    /// Replace text everywhere it matches (or everywhere a kind of text matches: email, phone, iban, card, date, url), as editing it in the app would.
    Replace(cmd::edit::ReplaceArgs),
    /// Repair accessibility metadata and structure, and set title, language, figure alt text or decorative figures.
    AccessibilityRepair(cmd::standards::AccessibilityRepairArgs),
    /// Scan into a PDF: one JSON event a page, straightened, cropped, turned upright, blank pages left out, each page black and white (lossless JBIG2), grey or colour (JPEG), its text recognised; `--session` keeps the pages for more runs (the backs, after a jam) until `--finish`; `scan devices` and `scan status` say what is there.
    Scan(cmd::scan::ScanArgs),
    /// EXPERIMENTAL: remove text, image pixels and annotations under areas or search matches, verified by re-extracting.
    Redact(cmd::redact::RedactArgs),
    // Agent
    /// Every command with its flags and output schemas, for tool discovery.
    Commands(meta::CommandsArgs),
    /// Print the JSON Schema of a command's output (or of a schema name such as reader.info/1).
    Schema(meta::SchemaArgs),
    /// Run a plugin package (a TOML file, a package directory with assets, or a bundled plugin id) once on a JSON Event and optional PDF page context, with only the explicitly granted capabilities; prints reader.plugin/1 with any proposal preview, optionally saving the canvas texture or text output and applying the proposal to the PDF.
    Plugin(cmd::plugin::PluginArgs),
    /// Run many commands from JSON Lines on stdin, in parallel, in one process; results stream as JSON Lines.
    Batch(batch::BatchArgs),
    /// Serve every command as a tool over the Model Context Protocol (JSON-RPC on stdio).
    Mcp(mcp::McpArgs),
}

/// Run one parsed command.
pub fn dispatch(c: &Command, g: &Global) -> Result<(), Fail> {
    match c {
        Command::Info(a) => cmd::info::run(a, g),
        Command::Outline(a) => cmd::inspect::outline(a, g),
        Command::Links(a) => cmd::inspect::links(a, g),
        Command::Annotations(a) => cmd::inspect::annotations(a, g),
        Command::Certs(a) => cmd::sign::certs(a, g),
        Command::Sign(a) => cmd::sign::run(a, g),
        Command::Verify(a) => cmd::signatures::run(a, g, true),
        Command::Signatures(a) => cmd::signatures::run(a, g, false),
        Command::Forms(a) => cmd::inspect::forms(a, g),
        Command::Form(a) => cmd::form::form(a, g),
        Command::Scripts(a) => cmd::script::run(a, g),
        Command::Script(a) => cmd::script::script(a, g),
        Command::Attachments(a) => cmd::inspect::attachments(a, g),
        Command::Media(a) => cmd::media::run(a, g),
        Command::Fonts(a) => cmd::inspect::fonts(a, g),
        Command::Runs(a) => cmd::inspect::runs(a, g),
        Command::Blocks(a) => cmd::inspect::blocks(a, g),
        Command::Images(a) => cmd::images::run(a, g),
        Command::Models(a) => cmd::models::run(a, g),
        Command::Layers(a) => cmd::inspect::layers(a, g),
        Command::Destinations(a) => cmd::inspect::destinations(a, g),
        Command::Labels(a) => cmd::inspect::labels(a, g),
        Command::Standards(a) => cmd::standards::standards(a, g),
        Command::Text(a) => cmd::text::run(a, g),
        Command::Words(a) => cmd::text::words(a, g),
        Command::Export(a) => cmd::export::run(a, g),
        Command::Chars(a) => cmd::text::chars(a, g),
        Command::Search(a) => cmd::search::run(a, g),
        Command::Find(a) => cmd::find::run(a, g),
        Command::Grep(a) => cmd::search::grep(a, g),
        Command::Ocr(a) => cmd::ocr::run(a, g),
        Command::Render(a) => cmd::render::run(a, g),
        Command::Print(a) => cmd::print::run(a, g),
        Command::Diff(a) => cmd::diff::run(a, g),
        Command::Textdiff(a) => cmd::diff::textdiff(a, g),
        Command::Split(a) => cmd::edit::split(a, g),
        Command::Merge(a) => cmd::edit::merge(a, g),
        Command::Pages(a) => cmd::edit::pages(a, g),
        Command::Rotate(a) => cmd::edit::rotate(a, g),
        Command::Crop(a) => cmd::edit::crop(a, g),
        Command::Resize(a) => cmd::edit::resize(a, g),
        Command::Nup(a) => cmd::p1::nup(a, g),
        Command::Booklet(a) => cmd::p1::booklet(a, g),
        Command::Margins(a) => cmd::p1::margins(a, g),
        Command::Watermarks(a) => cmd::p1::watermarks(a, g),
        Command::HeaderFooter(a) => cmd::p1::header_footer(a, g),
        Command::Greyscale(a) => cmd::p1::greyscale(a, g),
        Command::Pdfa(a) => cmd::p1::pdfa(a, g),
        Command::Compress(a) => cmd::edit::compress(a, g),
        Command::Optimize(a) => cmd::edit::optimize(a, g),
        Command::Decrypt(a) => cmd::edit::decrypt(a, g),
        Command::Repair(a) => cmd::repair::run(a, g),
        Command::Encrypt(a) => cmd::edit::encrypt(a, g),
        Command::Metadata(a) => cmd::edit::metadata(a, g),
        Command::Layer(a) => cmd::document::layer(a, g),
        Command::Attach(a) => cmd::document::attach(a, g),
        Command::Dest(a) => cmd::document::dest(a, g),
        Command::PageLabels(a) => cmd::document::page_labels(a, g),
        Command::Viewer(a) => cmd::document::viewer(a, g),
        Command::Transition(a) => cmd::transition::transition(a, g),
        Command::Stamp(a) => cmd::stamp::stamp(a, g),
        Command::StampBetaald(a) => cmd::stamp::stamp_betaald(a, g),
        Command::Number(a) => cmd::stamp::number(a, g),
        Command::Link(a) => cmd::annotate::link(a, g),
        Command::Annotate(a) => cmd::annotate::annotate(a, g),
        Command::ImagesToPdf(a) => cmd::edit::images_to_pdf(a, g),
        Command::Create(a) => cmd::create::create(a, g),
        Command::Draw(a) => cmd::draw::draw(a, g),
        Command::AddText(a) => cmd::draw::add_text(a, g),
        Command::AddImage(a) => cmd::draw::add_image(a, g),
        Command::EditImage(a) => cmd::edit::edit_image(a, g),
        Command::EditText(a) => cmd::edit::edit_text(a, g),
        Command::Replace(a) => cmd::edit::replace(a, g),
        Command::AccessibilityRepair(a) => cmd::standards::repair(a, g),
        Command::Scan(a) => cmd::scan::run(a, g),
        Command::Redact(a) => cmd::redact::run(a, g),
        Command::Plugin(a) => cmd::plugin::run(a, g),
        Command::Commands(a) => meta::commands(a, g),
        Command::Schema(a) => meta::schema(a, g),
        Command::Batch(a) => batch::run(a, g),
        Command::Mcp(a) => mcp::run(a, g),
    }
}

/// Parse and run an argument vector in-process with output captured (`batch`, `mcp`):
/// the exit status and what the command printed.
pub fn run_captured(argv: &[String], defaults: &Global) -> (u8, out::Captured) {
    let (code, mut cap) = out::capture(|| {
        let mut full = vec![out::BIN.to_string()];
        full.extend(argv.iter().cloned());
        match Cli::try_parse_from(&full) {
            Ok(cli) => {
                let mut g = cli.global.clone();
                if g.threads == 0 {
                    g.threads = defaults.threads;
                }
                reader_ops::set_default_threads(g.threads);
                g.json |= defaults.json;
                out::set_quiet(g.quiet);
                // A captured job must never load native code or use a personal signing key.
                if matches!(cli.command, Command::Sign(_) | Command::Certs(_)) {
                    return Fail::usage("signing and certificate management require a direct invocation").report_code(true);
                }
                if matches!(cli.command, Command::Batch(_) | Command::Mcp(_)) {
                    return Fail::usage("batch and mcp can't run inside batch or mcp").report_code(true);
                }
                match dispatch(&cli.command, &g) {
                    Ok(()) => 0,
                    Err(f) => f.report_code(true),
                }
            }
            Err(e) => {
                let code = if e.use_stderr() { 2 } else { 0 };
                if code == 0 {
                    let _ = out::emit(e.to_string().as_bytes());
                } else {
                    let f = Fail::usage(e.to_string().trim().to_string()).hint(format!("`{} commands --json` lists every command and flag", out::BIN));
                    f.report_code(true);
                }
                code
            }
        }
    });
    cap.stderr.truncate(1 << 20);
    (code, cap)
}

fn main() -> ExitCode {
    // The app's log folder, `cli.log`, opened only once there's something to say: a run that
    // goes well writes nothing. Stderr is the CLI's own messages; `READER_LOG` adds logs.
    reader_log::init(reader_log::Config {
        dir: reader_log::logs_dir(brand::BUNDLE_ID),
        file: "cli.log",
        header: format!("{} CLI {} ({})", brand::NAME, env!("CARGO_PKG_VERSION"), reader_log::COMMIT),
        targets: vec!["reader", env!("CARGO_CRATE_NAME")],
        env: brand::env_var("LOG"),
        stderr: None,
        eager: false,
        debug: true,
        saved: None,
        sink: None,
    });
    let cli = Cli::parse();
    out::set_quiet(cli.global.quiet);
    // --threads for work that takes no count of its own (Reduce File Size's image step).
    reader_ops::set_default_threads(cli.global.threads);
    // Commands that may scan run with the main thread's run loop going, which ImageCaptureCore
    // answers on (macOS); the rest don't start the thread it costs.
    let result = if matches!(cli.command, Command::Scan(_) | Command::Batch(_) | Command::Mcp(_)) {
        reader_scan::main_loop(|| dispatch(&cli.command, &cli.global))
    } else {
        dispatch(&cli.command, &cli.global)
    };
    let code = match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(f) => {
            out::log_failure(&f);
            f.report(cli.global.json)
        }
    };
    reader_log::flush();
    code
}
