use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct MSATokenRequest {
    pub client_id: String,
    #[serde(default)]
    pub allow_ui: bool,
    #[serde(default, alias = "MSAFullTrust")]
    pub msa_full_trust: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct MSATokenResponse {
    pub token: String,
    pub expiry: i64,
    pub device_rps: String,
    pub device_expiry: i64,
}

// Fork addition: XUserGetTokenAndSignature through xodus-service.
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct XstsTokenRequest {
    /// Title id in hex, as in MicrosoftGame.config (e.g. 700fe2b1)
    pub title_id: String,
    pub msa_app_id: String,
    pub url: String,
    #[serde(default)]
    pub force_refresh: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct XstsTokenResponse {
    /// "XBL3.0 x=<uhs>;<token>", or empty if the URL needs no token
    pub token: String,
    pub expiry: i64,
    /// The account's real XUID (decimal) and gamertag
    pub xuid: String,
    pub gamertag: String,
}
