//! AI model tagging from process command lines (pure, platform independent).

/// Extracts `org/repo` from a Hugging Face `models--org--repo` cache path.
pub fn hf_model_repo(cmdline: &str) -> Option<String> {
    for word in cmdline.split(|c: char| c.is_whitespace() || matches!(c, '"' | '\'')) {
        let Some(at) = word.find("models--") else { continue };
        let rest = &word[at + 8..];
        let end = rest.find(['\\', '/', '"', '\'']).unwrap_or(rest.len());
        let mut it = rest[..end].split("--");
        let (Some(org), Some(repo)) = (it.next(), it.next()) else { continue };
        if org.is_empty() || repo.is_empty() {
            continue;
        }
        return Some(format!("{org}/{repo}"));
    }
    None
}

/// Builds an `[ AI: <model> ]` tag, including Hugging Face `org/repo` paths.
pub fn detect_ai_model_tag(process_name: &str, cmdline: &str) -> Option<String> {
    let hf = hf_model_repo(cmdline);
    let (name, lower) = (process_name.to_ascii_lowercase(), cmdline.to_ascii_lowercase());
    let engines = ["ollama", "llama-server", "llama", "lm-studio", "comfyui"];
    let engine = engines.iter().any(|&e| name.contains(e) || lower.contains(e))
        || (name.contains("python") && lower.contains("model"));
    if !engine && hf.is_none() {
        return None;
    }
    let model = hf.or_else(|| extract_model_token(cmdline)).unwrap_or_else(|| "local".to_string());
    Some(format!("[ AI: {model} ]"))
}

fn extract_model_token(cmd: &str) -> Option<String> {
    let lower = cmd.to_ascii_lowercase();
    for marker in ["--model=", "--model ", "-m=", "-m ", " run "] {
        let word =
            lower.find(marker).and_then(|p| cmd[p + marker.len()..].split_whitespace().next());
        let token = word.map(|w| w.trim().trim_matches('"').trim_matches('\''));
        if token.is_some_and(|t| !t.is_empty()) {
            return token.map(str::to_string);
        }
    }
    cmd.split_whitespace()
        .map(|w| w.trim().trim_matches('"').trim_matches('\''))
        .find(|t| {
            t.to_ascii_lowercase().ends_with(".gguf")
                || t.to_ascii_lowercase().ends_with(".safetensors")
        })
        .map(|t| t.rsplit(['/', '\\']).next().unwrap_or(t).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn malformed_hf_token_does_not_abort_the_scan() {
        let cmd = "python models--broken C:\\cache\\models--meta-llama--Llama-3.1-8B\\snapshots";
        assert_eq!(hf_model_repo(cmd), Some("meta-llama/Llama-3.1-8B".to_string()));
        assert_eq!(hf_model_repo("models-- x"), None, "no second segment anywhere");
    }

    #[test]
    fn empty_org_or_repo_token_is_skipped() {
        let cmd = "run models----repo then models--org--repo";
        assert_eq!(hf_model_repo(cmd), Some("org/repo".to_string()));
    }
}
