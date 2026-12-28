//! Runs the real program against stand-in launchers, a stand-in Steam and a local
//! download server, so no launcher, account or internet connection is needed.

use std::{
    fs,
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::Arc,
    thread,
};

use tempfile::TempDir;

const CONFIG: &str = r#""InstallConfigStore"
{
	"Software"
	{
		"Valve"
		{
			"Steam"
			{
				"CompatToolMapping"
				{
					"620"
					{
						"name"		"GE-Proton10-20"
						"config"		""
						"priority"		"250"
					}
					"400"
					{
						"name"		"proton_9"
						"config"		""
						"priority"		"250"
					}
				}
				"KeepMe"		"yes"
			}
		}
	}
}
"#;

/// A home folder of its own, whose only way out is a proxy that refuses every other host.
struct Computer {
    home: TempDir,
    port: u16,
}

impl Computer {
    fn new(files: Vec<(&'static str, Vec<u8>)>) -> Self {
        let home = tempfile::tempdir().unwrap();
        let port = serve(files);
        let computer = Self { home, port };
        let settings = format!(r#"{{"proxy":"http://127.0.0.1:{port}"}}"#);
        computer.write(".config/proton-manager/settings.json", &settings);
        for program in ["steam", "lutris", "heroic", "bottles"] {
            computer.write(&format!("bin/{program}"), "");
        }
        computer
    }

    fn path(&self, path: &str) -> PathBuf {
        self.home.path().join(path)
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.path(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// Stores a release list where the program keeps the ones it has downloaded.
    fn releases(&self, provider: &str, releases: &[(&str, &str)]) {
        let releases: Vec<_> = releases
            .iter()
            .map(|(tag, file)| {
                let url = format!("http://127.0.0.1:{}/{file}", self.port);
                let arm = cfg!(target_arch = "aarch64") && tag.starts_with("GE-Proton");
                let name = if arm { file.replace(".tar.gz", "-aarch64.tar.gz") } else { file.to_string() };
                serde_json::json!({
                    "tag_name": tag,
                    "assets": [{ "name": name, "size": 1, "browser_download_url": url }],
                })
            })
            .collect();
        let text = serde_json::to_string(&releases).unwrap();
        self.write(&format!(".cache/proton-manager/{provider}.json"), &text);
    }

    /// Runs the program; `Err` holds what it printed as the error.
    fn run(&self, args: &[&str]) -> Result<String, String> {
        let output = Command::new(env!("CARGO_BIN_EXE_proton-manager"))
            .args(args)
            .env("HOME", self.home.path())
            .env("PATH", self.path("bin"))
            .env("XDG_DATA_DIRS", self.path("share"))
            .env_remove("XDG_DATA_HOME")
            .env_remove("XDG_CONFIG_HOME")
            .env_remove("XDG_CACHE_HOME")
            .env_remove("NO_PROXY")
            .env_remove("no_proxy")
            .output()
            .unwrap();
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
        if output.status.success() { Ok(text(&output.stdout)) } else { Err(text(&output.stderr)) }
    }
}

fn serve(files: Vec<(&'static str, Vec<u8>)>) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let files = Arc::new(files);
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let files = files.clone();
            thread::spawn(move || answer(stream, &files, port));
        }
    });
    port
}

fn answer(stream: TcpStream, files: &[(&str, Vec<u8>)], port: u16) -> Option<()> {
    let mut reader = BufReader::new(stream.try_clone().ok()?);
    let mut stream = stream;
    loop {
        let mut request = String::new();
        reader.read_line(&mut request).ok().filter(|read| *read > 0)?;
        let mut header = String::new();
        while header != "\r\n" {
            header.clear();
            reader.read_line(&mut header).ok().filter(|read| *read > 0)?;
        }
        let target = request.split(' ').nth(1)?;
        if request.starts_with("CONNECT ") {
            if target == format!("127.0.0.1:{port}") {
                stream.write_all(b"HTTP/1.1 200 OK\r\n\r\n").ok()?;
                continue;
            }
            return stream.write_all(b"HTTP/1.1 502 Offline\r\nContent-Length: 0\r\n\r\n").ok();
        }
        let file = files.iter().find(|(name, _)| target.ends_with(&format!("/{name}")));
        let (status, body) = file.map_or(("404 Not Found", &[][..]), |(_, body)| ("200 OK", body));
        write!(stream, "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).ok()?;
        return stream.write_all(body).ok();
    }
}

/// A `.tar.gz` with one folder that holds one file.
fn archive(folder: &str, file: &str, text: &str) -> Vec<u8> {
    let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    let mut tar = tar::Builder::new(gz);
    let mut header = tar::Header::new_gnu();
    header.set_size(text.len() as u64);
    header.set_mode(0o755);
    tar.append_data(&mut header, format!("{folder}/{file}"), text.as_bytes()).unwrap();
    tar.into_inner().unwrap().finish().unwrap()
}

fn tool_vdf(name: &str) -> String {
    format!("\"compatibilitytools\"\n{{\n  \"compat_tools\"\n  {{\n    \"{name}\"\n    {{\n    }}\n  }}\n}}\n")
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

/// A process that Linux lists as `steam`, which is how the program looks for it.
struct FakeSteam(Child);

impl FakeSteam {
    fn start(dir: &Path) -> Self {
        let script = dir.join("steam");
        fs::write(&script, "#!/bin/sh\necho ready\nread -r wait\n").unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        let mut child = Command::new(&script).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        BufReader::new(child.stdout.as_mut().unwrap()).read_line(&mut String::new()).unwrap();
        Self(child)
    }
}

impl Drop for FakeSteam {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn steam_is_running() -> bool {
    fs::read_dir("/proc").unwrap().flatten().any(|entry| {
        let name = entry.file_name().into_string().unwrap_or_default();
        name.parse::<u32>().is_ok()
            && fs::read_to_string(entry.path().join("comm")).is_ok_and(|comm| comm.trim() == "steam")
    })
}

// One test, because every part depends on whether a `steam` process exists.
#[test]
fn steam_update_moves_games_and_waits_while_steam_runs() {
    assert!(!steam_is_running(), "close Steam to run this test");
    let new = archive("GE-Proton11-19", "compatibilitytool.vdf", &tool_vdf("GE-Proton11-19"));
    let computer = Computer::new(vec![("GE-Proton11-19.tar.gz", new)]);
    computer.releases(
        "proton-ge",
        &[("GE-Proton11-19", "GE-Proton11-19.tar.gz"), ("GE-Proton10-20", "GE-Proton10-20.tar.gz")],
    );
    let config = ".local/share/Steam/config/config.vdf";
    let tools = computer.path(".local/share/Steam/compatibilitytools.d");
    let old = ".local/share/Steam/compatibilitytools.d/GE-Proton10-20/compatibilitytool.vdf";
    computer.write(config, CONFIG);
    computer.write(old, &tool_vdf("GE-Proton10-20"));
    let read = || fs::read_to_string(computer.path(config)).unwrap();

    // Steam would overwrite an edit made now, so the game and its version must stay.
    let running = FakeSteam::start(computer.home.path());
    assert!(steam_is_running());
    let refused = computer.run(&["uninstall", "GE-Proton10-20"]).unwrap_err();
    assert!(refused.contains("close Steam first"), "{refused}");
    assert!(computer.run(&["update"]).unwrap().contains("close Steam first"));
    assert_eq!(names(&tools), ["GE-Proton10-20", "GE-Proton11-19"]);
    assert_eq!(read(), CONFIG);
    drop(running);

    fs::remove_dir_all(tools.join("GE-Proton11-19")).unwrap();
    computer.run(&["update"]).unwrap();
    assert_eq!(names(&tools), ["GE-Proton11-19"]);
    assert_eq!(read(), CONFIG.replace("GE-Proton10-20", "GE-Proton11-19"), "only that game may change");
    assert!(computer.run(&["update"]).unwrap().contains("up to date"));

    computer.run(&["uninstall", "GE-Proton11-19"]).unwrap();
    assert!(names(&tools).is_empty());
    let left = read();
    assert!(!left.contains("\"620\"") && left.contains("proton_9") && left.contains("KeepMe"), "{left}");
}

#[test]
fn installs_into_the_folder_each_launcher_reads() {
    let computer = Computer::new(vec![
        ("GE-Proton11-19.tar.gz", archive("GE-Proton11-19", "proton", "ge")),
        ("wine-11.23-amd64.tar.gz", archive("wine-11.23-amd64", "bin/wine", "wine")),
        ("dxvk-3.2.tar.gz", archive("dxvk-3.2", "x64/d3d11.dll", "dxvk")),
    ]);
    computer.releases("proton-ge", &[("GE-Proton11-19", "GE-Proton11-19.tar.gz")]);
    computer.releases("wine-vanilla", &[("11.23", "wine-11.23-amd64.tar.gz")]);
    computer.releases("dxvk-doitsujin", &[("v3.2", "dxvk-3.2.tar.gz")]);
    for root in [".local/share/lutris", ".config/heroic", ".local/share/bottles"] {
        fs::create_dir_all(computer.path(root)).unwrap();
    }
    let found = computer.run(&["launchers"]).unwrap();
    let found: Vec<&str> = found.lines().filter_map(|line| line.split(' ').next()).collect();
    assert_eq!(found, ["lutris", "heroic", "bottles"]);

    for (launcher, tool, file) in [
        ("lutris", "proton-ge", ".local/share/lutris/runners/wine/GE-Proton11-19/proton"),
        ("lutris", "wine-vanilla", ".local/share/lutris/runners/wine/wine-11.23-amd64/bin/wine"),
        ("lutris", "dxvk-doitsujin", ".local/share/lutris/runtime/dxvk/dxvk-3.2/x64/d3d11.dll"),
        ("heroic", "proton-ge", ".config/heroic/tools/proton/GE-Proton11-19/proton"),
        ("heroic", "wine-vanilla", ".config/heroic/tools/wine/wine-11.23-amd64/bin/wine"),
        ("bottles", "proton-ge", ".local/share/bottles/runners/GE-Proton11-19/proton"),
        ("bottles", "wine-vanilla", ".local/share/bottles/runners/kron4ek-wine-11.23-amd64/bin/wine"),
        ("bottles", "dxvk-doitsujin", ".local/share/bottles/dxvk/dxvk-3.2/x64/d3d11.dll"),
    ] {
        // The other two only have builds for x86-64.
        if cfg!(target_arch = "aarch64") && tool != "proton-ge" {
            continue;
        }
        computer.run(&["--launcher", launcher, "install", tool]).unwrap();
        assert!(computer.path(file).is_file(), "{launcher} {tool}");
        let path = computer.path(file);
        let is_tool = |dir: &&Path| ["proton", "bin/wine", "x64"].iter().any(|inside| dir.join(inside).exists());
        let folder = path.ancestors().find(is_tool).unwrap();
        let name = folder.file_name().unwrap().to_str().unwrap();
        assert!(computer.run(&["--launcher", launcher, "list"]).unwrap().lines().any(|line| line == name));
        computer.run(&["--launcher", launcher, "uninstall", name]).unwrap();
        assert!(!folder.exists(), "{launcher} {tool}");
    }
}

#[test]
fn a_failed_download_leaves_nothing_behind() {
    let mut cut = archive("GE-Proton11-19", "proton", "ge");
    cut.truncate(cut.len() - 6);
    let computer = Computer::new(vec![("GE-Proton11-19.tar.gz", cut)]);
    computer.releases(
        "proton-ge",
        &[("GE-Proton11-19", "GE-Proton11-19.tar.gz"), ("GE-Proton11-18", "GE-Proton11-18.tar.gz")],
    );
    let tools = computer.path(".local/share/Steam/compatibilitytools.d");
    fs::create_dir_all(&tools).unwrap();
    for version in ["GE-Proton11-19", "GE-Proton11-18"] {
        assert!(computer.run(&["install", "proton-ge", version]).is_err(), "{version}");
        assert!(names(&tools).is_empty(), "{version}: {:?}", names(&tools));
    }
}

#[test]
fn without_a_list_or_a_connection_it_reports_an_error() {
    let computer = Computer::new(Vec::new());
    assert!(computer.run(&["install", "proton-ge"]).unwrap_err().contains("proton-manager:"));
    assert!(computer.run(&["list"]).unwrap_err().contains("no launcher was found"));
}

#[test]
fn commands_for_other_programs_print_json() {
    let computer = Computer::new(Vec::new());
    computer.releases(
        "proton-ge",
        &[("GE-Proton11-19", "GE-Proton11-19.tar.gz"), ("GE-Proton10-20", "GE-Proton10-20.tar.gz")],
    );
    computer.write(".local/share/Steam/config/config.vdf", CONFIG);
    let old = ".local/share/Steam/compatibilitytools.d/GE-Proton10-20";
    computer.write(&format!("{old}/compatibilitytool.vdf"), &tool_vdf("GE-Proton10-20"));
    let json = |args: &[&str]| -> serde_json::Value {
        serde_json::from_str(&computer.run(&[args, &["--json"]].concat()).unwrap()).unwrap()
    };

    let folder = computer.path(old);
    assert_eq!(json(&["list"]), serde_json::json!([{ "tool": "proton-ge", "folder": "GE-Proton10-20", "path": folder }]));
    let releases = json(&["list", "proton-ge"]);
    assert_eq!(releases[0]["folder"], "GE-Proton11-19");
    assert_eq!(releases[0]["url"], format!("http://127.0.0.1:{}/GE-Proton11-19.tar.gz", computer.port));
    let update = serde_json::json!([{ "tool": "proton-ge", "installed": "GE-Proton10-20", "latest": "GE-Proton11-19" }]);
    assert_eq!(json(&["outdated"]), update);
    let found = json(&["search", "LUXTORPEDA"]);
    assert_eq!((found[0]["id"].as_str(), found.as_array().unwrap().len()), (Some("luxtorpeda"), 1));
    assert_eq!(json(&["search", "no such tool"]), serde_json::json!([]));

    let cache = computer.path(".cache/proton-manager");
    assert_eq!(json(&["cache"])["path"], cache.to_str().unwrap());
    assert!(json(&["cache"])["size"].as_u64().unwrap() > 0);
    computer.run(&["cache", "clear"]).unwrap();
    assert!(!cache.join("proton-ge.json").exists());
    assert!(folder.is_dir(), "clearing the cache must keep installed versions");
    assert!(computer.run(&["uninstall", "x", "--json"]).is_err());
}

#[test]
fn a_tool_of_the_users_catalog_is_listed_and_needs_https() {
    let computer = Computer::new(Vec::new());
    let catalog = r#"{"tools": [{"id": "mine", "title": "Mine", "category": "Proton", "releases": "https://example.com/mine.json"}]}"#;
    computer.write("mine.json", catalog);
    let settings = format!(r#"{{"proxy":"http://127.0.0.1:{}","catalog":"~/mine.json"}}"#, computer.port);
    computer.write(".config/proton-manager/settings.json", &settings);
    let release = |tag: &str, scheme: &str| {
        let url = format!("{scheme}://example.com/{tag}.tar.gz");
        serde_json::json!({ "tag_name": tag, "assets": [{ "name": format!("{tag}.tar.gz"), "browser_download_url": url }] })
    };
    let releases = serde_json::json!([release("Mine-2", "http"), release("Mine-1", "https")]);
    computer.write(".cache/proton-manager/custom-mine.json", &releases.to_string());

    assert_eq!(computer.run(&["list", "custom-mine"]).unwrap(), "Mine-1\n");
    assert!(computer.run(&["list", "mine"]).is_err());
}
