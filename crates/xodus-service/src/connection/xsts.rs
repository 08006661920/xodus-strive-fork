// Fork addition: per-URL XSTS tokens for games (XUserGetTokenAndSignature).
// Flow: SISU with the game's MSA AppId → title endpoints → XSTS for the relying party.
use std::collections::HashMap;
use std::sync::LazyLock;

use tokio::sync::Mutex;
use xodus::models::xbox::TitleMgtResponse;
use xodus::models::xgameruntime::xuser::{XstsTokenRequest, XstsTokenResponse};

use crate::simple_context::SimpleContext;

type Err = Box<dyn std::error::Error + Send + Sync>;

struct TitleSession {
    auth: xal::XalAuthenticator,
    sisu: xal::response::SisuRPSAuthorizationResponse,
    device: xal::response::DeviceToken,
    endpoints: TitleMgtResponse,
    defaults: TitleMgtResponse,
    /// The user's real identity (xid/gtg claims of the Xbox Live XSTS)
    xuid: String,
    gamertag: String,
}

#[derive(Default)]
struct State {
    titles: HashMap<String, TitleSession>,
    tokens: HashMap<(String, String), (String, i64)>,
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(|| Mutex::new(State::default()));

fn err(msg: impl Into<String>) -> Err {
    Box::new(std::io::Error::other(msg.into()))
}

async fn open_title(context: &SimpleContext, req: &XstsTokenRequest) -> Result<TitleSession, Err> {
    let title = i64::from_str_radix(req.title_id.trim_start_matches("0x"), 16)?;
    let (mut auth, sisu, device) =
        xodus::auth::do_sisu(&context.client, context.tokens(), &req.msa_app_id, title)
            .await
            .map_err(|e| err(format!("SISU: {e}")))?;
    let live = auth
        .get_xsts_token(
            Some(&device),
            Some(&sisu.title_token),
            Some(&sisu.user_token),
            "http://xboxlive.com",
        )
        .await?;
    let claim = |k: &str| {
        live.display_claims
            .as_ref()
            .and_then(|c| c.xui.first())
            .and_then(|m| m.get(k))
            .cloned()
            .unwrap_or_default()
    };
    let (uhs, xuid, gamertag) = (claim("uhs"), claim("xid"), claim("gtg"));
    let body = context
        .client
        .get(format!(
            "https://title.mgt.xboxlive.com/titles/{title}/endpoints"
        ))
        .header("x-xbl-contract-version", "1")
        .header("Authorization", format!("XBL3.0 x={uhs};{}", live.token))
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;
    let endpoints: TitleMgtResponse = serde_json::from_str(&body)?;
    let defaults = xodus::api::xbox::title::get_title_management(&context.client).await?;
    tracing::info!(
        "XSTS: title {} opened, {} title endpoints + {} general ones",
        req.title_id,
        endpoints.end_points.len(),
        defaults.end_points.len()
    );
    Ok(TitleSession {
        auth,
        sisu,
        device,
        endpoints,
        defaults,
        xuid,
        gamertag,
    })
}

pub async fn get(context: &SimpleContext, req: XstsTokenRequest) -> Result<XstsTokenResponse, Err> {
    let mut state = STATE.lock().await;
    let now = chrono::Utc::now().timestamp();
    // ForceRefresh only skips the token cache; the SISU session is reused (redoing it takes ~4 s)
    if !state.titles.contains_key(&req.title_id) {
        let s = open_title(context, &req).await?;
        state.titles.insert(req.title_id.clone(), s);
    }
    let session = state.titles.get(&req.title_id).unwrap();
    let (xuid, gamertag) = (session.xuid.clone(), session.gamertag.clone());
    let reply = |token: String, expiry: i64| XstsTokenResponse {
        token,
        expiry,
        xuid: xuid.clone(),
        gamertag: gamertag.clone(),
    };
    // Empty Url: the game only wants the identity (XUID/gamertag)
    if req.url.is_empty() {
        return Ok(reply(String::new(), 0));
    }
    // Title endpoints first; if none has a relying party (e.g. only the "*" wildcard),
    // the general Xbox Live ones (*.xboxlive.com → http://xboxlive.com), like Windows does.
    // wss/ws are looked up as https/http (endpoints only list those protocols)
    let url = if let Some(r) = req.url.strip_prefix("wss://") {
        format!("https://{r}")
    } else if let Some(r) = req.url.strip_prefix("ws://") {
        format!("http://{r}")
    } else {
        req.url.clone()
    };
    let rp = xodus::api::xbox::title::get_endpoint(&url, &session.endpoints)
        .and_then(|e| e.relying_party.clone())
        .or_else(|| {
            xodus::api::xbox::title::get_endpoint(&url, &session.defaults)
                .and_then(|e| e.relying_party.clone())
        });
    let Some(rp) = rp else {
        tracing::info!("XSTS: {} needs no token", req.url);
        return Ok(reply(String::new(), 0));
    };
    let key = (req.title_id.clone(), rp.clone());
    if !req.force_refresh {
        if let Some((tok, exp)) = state.tokens.get(&key) {
            if *exp > now + 300 {
                return Ok(reply(tok.clone(), *exp));
            }
        }
    }
    let session = state.titles.get_mut(&req.title_id).unwrap();
    let x = session
        .auth
        .get_xsts_token(
            Some(&session.device),
            Some(&session.sisu.title_token),
            Some(&session.sisu.user_token),
            &rp,
        )
        .await?;
    let uhs = x
        .display_claims
        .as_ref()
        .and_then(|c| c.xui.first())
        .and_then(|m| m.get("uhs"))
        .cloned()
        .unwrap_or_default();
    let header = format!("XBL3.0 x={uhs};{}", x.token);
    let exp = x.not_after.timestamp();
    tracing::info!(
        "XSTS: token for {rp} ({}), expires {}",
        req.url,
        x.not_after
    );
    state.tokens.insert(key, (header.clone(), exp));
    Ok(reply(header, exp))
}
