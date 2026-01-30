mod clipboard_watcher;

use clipboard_watcher::{Seat, Watcher};
use std::time::{SystemTime, UNIX_EPOCH};
use std::os::unix::net::{UnixListener, UnixStream};
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};

const DEFAULT_MAX_HISTORY: usize = 100;
const SOCKET_PATH: &str = "/tmp/myclip.sock";

#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct ClipboardEntry {
    content: String,
    timestamp: u64,
}

#[derive(serde::Serialize, serde::Deserialize)]
enum Command {
    GetHistory,
    GetHistoryDmenu,
    CopyItem(usize),
    CopyByContent(String),
}

#[derive(serde::Serialize, serde::Deserialize)]
enum Response {
    History(Vec<ClipboardEntry>),
    Success(String),
    Error(String),
}

fn get_timestamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();

    // Parse max history flag if present
    let mut max_history = DEFAULT_MAX_HISTORY;
    let mut quiet = false;
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--max-history" || args[i] == "-m" {
            if i + 1 >= args.len() {
                eprintln!("Error: --max-history requires a number");
                std::process::exit(1);
            }
            max_history = args[i + 1].parse().unwrap_or_else(|_| {
                eprintln!("Error: Invalid number for --max-history: {}", args[i + 1]);
                std::process::exit(1);
            });
            i += 2;
            continue;
        }
        if args[i] == "--quiet" || args[i] == "-q" {
            quiet = true;
            i += 1;
            continue;
        }
        i += 1;
    }

    // Check for command-line arguments
    if args.len() > 1 {
        match args[1].as_str() {
            "--history" | "-h" => {
                show_history(false);
                return;
            }
            "--dmenu" | "-d" => {
                show_history(true);
                return;
            }
            "--copy" | "-c" => {
                if args.len() < 3 {
                    eprintln!("Usage: {} --copy <number>", args[0]);
                    std::process::exit(1);
                }
                let index: usize = args[2].parse().unwrap_or_else(|_| {
                    eprintln!("Invalid number: {}", args[2]);
                    std::process::exit(1);
                });
                copy_from_history(index);
                return;
            }
            "--copy-by-content" => {
                if args.len() < 3 {
                    eprintln!("Usage: {} --copy-by-content <text>", args[0]);
                    std::process::exit(1);
                }
                let content = args[2..].join(" ");
                copy_by_content(&content);
                return;
            }
            "--help" => {
                print_help(&args[0]);
                return;
            }
            "--max-history" | "-m" => {
                // Already handled above, start monitor mode with custom max
            }
            "--quiet" | "-q" => {
                // Already handled above, start monitor mode in quiet mode
            }
            _ => {
                eprintln!("Unknown option: {}", args[1]);
                print_help(&args[0]);
                std::process::exit(1);
            }
        }
    }

    // Default: monitor mode
    monitor_mode(max_history, quiet);
}

fn print_help(program: &str) {
    println!("myclip - Personal Wayland clipboard manager");
    println!();
    println!("Usage:");
    println!("  {}                           Monitor clipboard (run in background)", program);
    println!("  {} --max-history <N>         Set max history size (default: {})", program, DEFAULT_MAX_HISTORY);
    println!("  {} -m <N>                    Short form of --max-history", program);
    println!("  {} --quiet                   Suppress all output (for systemd service)", program);
    println!("  {} -q                        Short form of --quiet", program);
    println!("  {} --history                 Show clipboard history from running monitor", program);
    println!("  {} -h                        Short form of --history", program);
    println!("  {} --dmenu                   Show history in dmenu-friendly format", program);
    println!("  {} -d                        Short form of --dmenu", program);
    println!("  {} --copy <N>                Copy item N from history to clipboard", program);
    println!("  {} -c <N>                    Short form of --copy", program);
    println!("  {} --copy-by-content <text>  Copy item matching text", program);
    println!("  {} --help                    Show this help", program);
    println!();
    println!("Note: Monitor must be running for --history and --copy to work");
    println!();
    println!("Examples:");
    println!("  {}                           # Start monitor with default 100 item history", program);
    println!("  {} --max-history 50          # Start monitor with 50 item history", program);
    println!("  {} --quiet --max-history 100 # Start monitor silently (for systemd)", program);
    println!("  {} --history                 # View current clipboard history", program);
    println!("  {} --copy 0                  # Copy most recent item back to clipboard", program);
    println!();
    println!("Dmenu integration:");
    println!("  {} --dmenu | wofi --dmenu -l 10 | cut -d: -f1 | xargs {} --copy", program, program);
}

fn send_command(cmd: Command) -> Result<Response, String> {
    let mut stream = UnixStream::connect(SOCKET_PATH)
        .map_err(|_| "Cannot connect to monitor. Is it running?".to_string())?;

    let json = serde_json::to_string(&cmd).unwrap();
    stream.write_all(json.as_bytes()).map_err(|e| e.to_string())?;
    stream.shutdown(std::net::Shutdown::Write).ok();

    let mut buffer = String::new();
    stream.read_to_string(&mut buffer).map_err(|e| e.to_string())?;

    serde_json::from_str(&buffer).map_err(|e| e.to_string())
}

fn show_history(dmenu_mode: bool) {
    let cmd = if dmenu_mode {
        Command::GetHistoryDmenu
    } else {
        Command::GetHistory
    };

    match send_command(cmd) {
        Ok(Response::History(history)) => {
            if history.is_empty() {
                if !dmenu_mode {
                    println!("No clipboard history yet.");
                }
                return;
            }

            if dmenu_mode {
                // Dmenu format: "0: first line preview"
                for (i, entry) in history.iter().enumerate() {
                    // Get first line or truncate long content
                    let preview = if let Some(first_line) = entry.content.lines().next() {
                        if first_line.len() > 100 {
                            format!("{}...", &first_line[..100])
                        } else {
                            first_line.to_string()
                        }
                    } else {
                        entry.content.chars().take(100).collect::<String>()
                    };
                    println!("{}: {}", i, preview);
                }
            } else {
                // Human-readable format
                println!("Clipboard History ({} items):\n", history.len());
                for (i, entry) in history.iter().enumerate() {
                    let preview = if entry.content.len() > 60 {
                        format!("{}...", &entry.content[..60])
                    } else {
                        entry.content.clone()
                    };
                    let preview = preview.replace('\n', " ");
                    println!("{:3}. {}", i, preview);
                }
                println!("\nUse --copy <N> to copy an item back to clipboard");
            }
        }
        Ok(_) => eprintln!("Unexpected response from monitor"),
        Err(e) => eprintln!("Error: {}", e),
    }
}

fn copy_from_history(index: usize) {
    match send_command(Command::CopyItem(index)) {
        Ok(Response::Success(msg)) => println!("{}", msg),
        Ok(Response::Error(err)) => eprintln!("Error: {}", err),
        Ok(_) => eprintln!("Unexpected response from monitor"),
        Err(e) => eprintln!("Error: {}", e),
    }
}

fn copy_by_content(content: &str) {
    match send_command(Command::CopyByContent(content.to_string())) {
        Ok(Response::Success(msg)) => println!("{}", msg),
        Ok(Response::Error(err)) => eprintln!("Error: {}", err),
        Ok(_) => eprintln!("Unexpected response from monitor"),
        Err(e) => eprintln!("Error: {}", e),
    }
}

fn handle_client(stream: UnixStream, history: &[ClipboardEntry]) {
    let mut stream = stream;
    let mut buffer = String::new();
    if stream.read_to_string(&mut buffer).is_err() {
        return;
    }

    let response = match serde_json::from_str::<Command>(&buffer) {
        Ok(Command::GetHistory) | Ok(Command::GetHistoryDmenu) => {
            Response::History(history.to_vec())
        }
        Ok(Command::CopyItem(index)) => {
            if index >= history.len() {
                Response::Error(format!("Index {} out of range (history has {} items)", index, history.len()))
            } else {
                let entry = &history[index];

                // Use wl-copy to set clipboard
                use std::process::Command;
                let child = Command::new("wl-copy")
                    .stdin(std::process::Stdio::piped())
                    .spawn();

                match child {
                    Ok(mut child) => {
                        if let Some(mut stdin) = child.stdin.take() {
                            let _ = stdin.write_all(entry.content.as_bytes());
                        }
                        let _ = child.wait();

                        let preview = if entry.content.len() > 60 {
                            format!("{}...", &entry.content[..60])
                        } else {
                            entry.content.clone()
                        }.replace('\n', " ");

                        Response::Success(format!("✓ Copied to clipboard: {}", preview))
                    }
                    Err(_) => Response::Error("Failed to run wl-copy. Make sure it's installed.".to_string())
                }
            }
        }
        Ok(Command::CopyByContent(content)) => {
            // Find first matching entry
            let matching_index = history.iter().position(|entry| {
                entry.content.contains(&content) || content.contains(&entry.content)
            });

            if let Some(index) = matching_index {
                let entry = &history[index];

                // Use wl-copy to set clipboard
                use std::process::Command;
                let child = Command::new("wl-copy")
                    .stdin(std::process::Stdio::piped())
                    .spawn();

                match child {
                    Ok(mut child) => {
                        if let Some(mut stdin) = child.stdin.take() {
                            let _ = stdin.write_all(entry.content.as_bytes());
                        }
                        let _ = child.wait();

                        let preview = if entry.content.len() > 60 {
                            format!("{}...", &entry.content[..60])
                        } else {
                            entry.content.clone()
                        }.replace('\n', " ");

                        Response::Success(format!("✓ Copied to clipboard: {}", preview))
                    }
                    Err(_) => Response::Error("Failed to run wl-copy. Make sure it's installed.".to_string())
                }
            } else {
                Response::Error("No matching clipboard entry found".to_string())
            }
        }
        Err(_) => Response::Error("Invalid command".to_string()),
    };

    let json = serde_json::to_string(&response).unwrap();
    let _ = stream.write_all(json.as_bytes());
}

fn monitor_mode(max_history: usize, quiet: bool) {
    if !quiet {
        println!("myclip - Monitoring clipboard (Ctrl+C to exit)");
        println!("Max history: {} items\n", max_history);
    }

    // Remove old socket if it exists
    let _ = std::fs::remove_file(SOCKET_PATH);

    // Create Unix socket for IPC
    let listener = UnixListener::bind(SOCKET_PATH)
        .expect("Failed to create Unix socket");

    if !quiet {
        println!("IPC socket created at {}", SOCKET_PATH);
    }

    // Initialize the watcher
    let mut watcher = match Watcher::init() {
        Ok(w) => w,
        Err(e) => {
            eprintln!("Error: {}", e);
            eprintln!("Make sure you're running under Wayland with wlr-data-control protocol support.");
            std::process::exit(1);
        }
    };

    if !quiet {
        println!("Monitoring clipboard changes...\n");
    }

    // Shared history between threads
    let history = Arc::new(Mutex::new(Vec::new()));
    let history_clone = Arc::clone(&history);

    // Spawn IPC handler thread
    std::thread::spawn(move || {
        loop {
            if let Ok((stream, _)) = listener.accept() {
                let hist = history_clone.lock().unwrap();
                handle_client(stream, &hist);
            }
        }
    });

    // Main loop - watch for clipboard changes
    loop {
        match watcher.watch_next(Seat::Unspecified) {
            Ok(clipboard_data) => {
                // Find the first text MIME type and display it
                let mut found_text = false;
                for data in clipboard_data {
                    if !found_text && (data.mime_type.starts_with("text/plain") || data.mime_type == "UTF8_STRING") {
                        if let Ok(text) = String::from_utf8(data.content.clone()) {
                            let trimmed = text.trim().to_string();
                            if !trimmed.is_empty() {
                                // Add to history (avoid duplicates)
                                let mut hist = history.lock().unwrap();

                                // Check if this content already exists in history
                                if let Some(existing_idx) = hist.iter().position(|e| e.content == trimmed) {
                                    // If it's already at position 0, do nothing
                                    if existing_idx > 0 {
                                        // Remove from old position and move to front
                                        hist.remove(existing_idx);
                                        hist.insert(0, ClipboardEntry {
                                            content: trimmed.clone(),
                                            timestamp: get_timestamp(),
                                        });
                                    }
                                } else {
                                    // New content, add to front
                                    hist.insert(0, ClipboardEntry {
                                        content: trimmed,
                                        timestamp: get_timestamp(),
                                    });

                                    // Keep only last max_history items (roll over old items)
                                    if hist.len() > max_history {
                                        hist.truncate(max_history);
                                    }
                                }

                                found_text = true;
                            }
                        }
                    }
                }
            }
            Err(clipboard_watcher::Error::ClipboardEmpty) => {
                // No clipboard data available right now
            }
            Err(e) => {
                eprintln!("Error: {}", e);
                break;
            }
        }
    }
}
