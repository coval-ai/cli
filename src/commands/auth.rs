use std::io::{self, Write};

use anyhow::Result;
use clap::Args;
use serde_json::json;

use crate::client::auth::auth_url;
use crate::client::CovalClient;
use crate::config::{mask_api_key, Config};
use crate::output::{emit_one, OutputContext};

#[derive(Args)]
pub struct LoginArgs {
    #[arg(long)]
    pub api_key: Option<String>,
}

pub async fn login(
    args: LoginArgs,
    api_url: Option<&str>,
    workspace: Option<&str>,
    ctx: &OutputContext,
) -> Result<()> {
    let api_key = if let Some(key) = args.api_key {
        key
    } else if ctx.agent {
        anyhow::bail!("API key is required in agent mode. Pass `coval login --api-key <key>`.")
    } else {
        print!("Enter your Coval API key: ");
        io::stdout().flush()?;
        let mut key = String::new();
        io::stdin().read_line(&mut key)?;
        key.trim().to_string()
    };

    if api_key.trim().is_empty() {
        anyhow::bail!("API key cannot be empty");
    }

    let mut config = Config::load().map_err(|_| {
        anyhow::anyhow!(
            "Could not read CLI configuration. Check `coval config path` before logging in."
        )
    })?;
    let url = auth_url(api_url)?;
    let origin = url.origin().ascii_serialization();
    CovalClient::check_access(&api_key, url, workspace).await?;
    if api_url.is_some() && api_url != config.api_url.as_deref() {
        config.api_url = Some(origin.clone());
    }
    config.api_key = Some(api_key);
    config.save()?;

    let path = Config::path();
    if ctx.agent {
        emit_one(
            ctx,
            "auth",
            "login",
            &json!({
                "authenticated": true,
                "api_url": origin,
                "config_path": path.display().to_string(),
            }),
        );
    } else {
        println!("Authenticated with {origin}.");
        println!("Credentials saved to {}", path.display());
    }
    Ok(())
}

pub fn whoami(api_key: Option<&str>, ctx: &OutputContext) {
    let masked = api_key
        .filter(|key| !key.trim().is_empty())
        .map(mask_api_key);
    if ctx.agent {
        emit_one(
            ctx,
            "auth",
            "whoami",
            &json!({
                "configured": masked.is_some(),
                "authenticated": masked.is_none().then_some(false),
                "api_key": masked,
            }),
        );
    } else if let Some(masked) = masked {
        println!("API key configured: {masked} (not verified). Run `coval agent doctor` to check access.");
    } else {
        println!("No API key configured. Run `coval login` to authenticate.");
    }
}
