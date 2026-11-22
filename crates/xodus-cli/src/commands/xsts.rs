// Fork addition: test XSTS tokens for a title (Strive: 700fe2b1).
// Prints only metadata (RP, expiry, length, claims), never the token.
use std::process::ExitCode;

use xodus::models::xbox::TitleMgtResponse;
use xodus::tokens::TokenManager;

pub async fn run(
    client: &reqwest::Client,
    tokens: &TokenManager,
    title_hex: String,
    urls: Vec<String>,
) -> ExitCode {
    let title_dec = i64::from_str_radix(&title_hex, 16).unwrap_or(0);
    let app_id =
        std::env::var("XODUS_MSA_APP_ID").unwrap_or_else(|_| "0000000040925F8D".to_string());
    let (mut auth, sisu, device) =
        match xodus::auth::do_sisu(client, tokens, &app_id, title_dec).await {
            Ok(r) => r,
            Err(e) => {
                eprintln!("SISU: {e}");
                return ExitCode::FAILURE;
            }
        };
    println!(
        "SISU ok: title expires {}, user expires {}",
        sisu.title_token.not_after, sisu.user_token.not_after
    );
    let live = match auth
        .get_xsts_token(
            Some(&device),
            Some(&sisu.title_token),
            Some(&sisu.user_token),
            "http://xboxlive.com",
        )
        .await
    {
        Ok(r) => r,
        Err(e) => {
            eprintln!("XSTS xboxlive.com: {e}");
            return ExitCode::FAILURE;
        }
    };
    let uhs = live
        .display_claims
        .as_ref()
        .and_then(|c| c.xui.first())
        .and_then(|m| m.get("uhs"))
        .cloned()
        .unwrap_or_default();
    let resp = client
        .get(format!(
            "https://title.mgt.xboxlive.com/titles/{title_dec}/endpoints"
        ))
        .header("x-xbl-contract-version", "1")
        .header("Authorization", format!("XBL3.0 x={uhs};{}", live.token))
        .send()
        .await;
    let eps: Option<TitleMgtResponse> = match resp {
        Ok(r) => {
            println!("title endpoints: HTTP {}", r.status());
            let b = r.text().await.unwrap_or_default();
            let _ = std::fs::write(
                std::env::var("XODUS_EP_DUMP").unwrap_or("/dev/null".into()),
                &b,
            );
            serde_json::from_str(&b)
                .map_err(|e| eprintln!("json: {e}"))
                .ok()
        }
        Err(e) => {
            eprintln!("endpoints: {e}");
            None
        }
    };
    let Some(eps) = eps else {
        return ExitCode::FAILURE;
    };
    for e in &eps.end_points {
        if !e.host.contains("xboxlive")
            && !e.host.contains("microsoft")
            && !e.host.contains("xboxservices")
        {
            println!(
                "  title endpoint: {} rp={:?} signature={:?}",
                e.host, e.relying_party, e.signature_policy_index
            );
        }
    }
    for u in &urls {
        let Some(ep) = xodus::api::xbox::title::get_endpoint(u, &eps) else {
            println!("{u}: no endpoint");
            continue;
        };
        println!(
            "{u}: host={} rp={:?} type={:?} signature={:?}",
            ep.host, ep.relying_party, ep.token_type, ep.signature_policy_index
        );
        let Some(rp) = ep.relying_party.clone() else {
            continue;
        };
        match auth
            .get_xsts_token(
                Some(&device),
                Some(&sisu.title_token),
                Some(&sisu.user_token),
                &rp,
            )
            .await
        {
            Ok(x) => println!(
                "  XSTS OK: expires {}, length {}, claims xui={}",
                x.not_after,
                x.token.len(),
                x.display_claims.as_ref().map(|c| c.xui.len()).unwrap_or(0)
            ),
            Err(e) => println!("  XSTS FAILED: {e}"),
        }
    }
    ExitCode::SUCCESS
}
