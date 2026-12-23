use std::{fs, path::Path};

use zed_extension_api::{
    self as zed,
    serde_json::{json, Value},
    settings::LspSettings,
    LanguageServerId, Result,
};

const LSP: &str = "ctrmml-lsp";
/// Release of language-server-ctrmml the extension is tested with.
const LSP_VERSION: &str = "0.10.0";

struct CtrmmlExtension;

/// The user's options over the defaults for Zed: plain lens titles without
/// file dialogs, and play and export as code actions. The defaults are
/// camelCase, because the server reads a snake_case key first.
fn initialization_options(user: Option<Value>) -> Value {
    let mut options = json!({
        "codeLensIcons": "text",
        "codeLensFileActions": false,
        "commandCodeActions": true,
        "clientCommands": [],
        "fmPickerHierarchy": false,
    });
    if let (Some(options), Some(Value::Object(user))) = (options.as_object_mut(), user) {
        options.extend(user);
    }
    options
}

/// The pinned server in the extension's directory, installed on first use.
fn installed_server(id: &LanguageServerId) -> Result<String> {
    use zed::{Architecture, DownloadedFileType, Os};

    let (platform, arch) = zed::current_platform();
    let (os, extension, file_type, binary) = match platform {
        Os::Mac => ("macos", "tar.gz", DownloadedFileType::GzipTar, LSP),
        Os::Linux => ("linux", "tar.gz", DownloadedFileType::GzipTar, LSP),
        Os::Windows => ("windows", "zip", DownloadedFileType::Zip, "ctrmml-lsp.exe"),
    };
    let directory = format!("{LSP}-v{LSP_VERSION}");
    let path = format!("{directory}/{binary}");
    if Path::new(&path).is_file() {
        return Ok(path);
    }

    zed::set_language_server_installation_status(
        id,
        &zed::LanguageServerInstallationStatus::Downloading,
    );
    let arch = match arch {
        Architecture::Aarch64 => "arm64",
        Architecture::X8664 => "x64",
        Architecture::X86 => return Err("unsupported architecture x86".to_string()),
    };
    let url = format!(
        "https://github.com/ulalume/language-server-ctrmml/releases/download/\
         v{LSP_VERSION}/{LSP}-{LSP_VERSION}-{os}-{arch}.{extension}"
    );
    // An interrupted download must not look like an installed server.
    let temp = format!(".download-{directory}");
    let _ = fs::remove_dir_all(&temp);
    zed::download_file(&url, &temp, file_type)
        .map_err(|err| format!("failed to download {url}: {err}"))?;
    zed::make_file_executable(&format!("{temp}/{binary}"))?;
    remove_installed();
    fs::rename(&temp, &directory).map_err(|err| format!("failed to install {LSP}: {err}"))?;
    Ok(path)
}

fn remove_installed() {
    for entry in fs::read_dir(".").into_iter().flatten().flatten() {
        if entry.file_name().to_string_lossy().starts_with(LSP) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

fn settings(id: &LanguageServerId, worktree: &zed::Worktree) -> LspSettings {
    LspSettings::for_worktree(id.as_ref(), worktree).unwrap_or_default()
}

impl zed::Extension for CtrmmlExtension {
    fn new() -> Self {
        Self
    }

    fn language_server_command(
        &mut self,
        id: &LanguageServerId,
        worktree: &zed::Worktree,
    ) -> Result<zed::Command> {
        let binary = settings(id, worktree).binary;
        let (path, args, env) = binary
            .map(|binary| (binary.path, binary.arguments, binary.env))
            .unwrap_or_default();
        Ok(zed::Command {
            command: match path.or_else(|| worktree.which(LSP)) {
                Some(path) => path,
                None => installed_server(id)?,
            },
            args: args.unwrap_or_default(),
            env: env.unwrap_or_default().into_iter().collect(),
        })
    }

    fn language_server_initialization_options(
        &mut self,
        id: &LanguageServerId,
        worktree: &zed::Worktree,
    ) -> Result<Option<Value>> {
        let user = settings(id, worktree).initialization_options;
        Ok(Some(initialization_options(user)))
    }

    /// The user's `settings` under `ctrmml`, the section the server pulls.
    fn language_server_workspace_configuration(
        &mut self,
        id: &LanguageServerId,
        worktree: &zed::Worktree,
    ) -> Result<Option<Value>> {
        let settings = settings(id, worktree).settings;
        Ok(Some(
            json!({ "ctrmml": settings.unwrap_or_else(|| json!({})) }),
        ))
    }
}

zed::register_extension!(CtrmmlExtension);
