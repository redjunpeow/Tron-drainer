use actix_web::{web, App, HttpResponse, HttpServer, Responder};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use chrono::Local;
use bip39::{Mnemonic, Language, Seed};
use hdwallet::{KeyChain, ExtendedPrivKey};
use sha3::{Digest, Keccak256};
use secp256k1::{SecretKey, Message, Secp256k1};
use reqwest::Client;
use serde_json::Value;
use hex::{decode, encode};

const MNEMONIC: &str = "fine bullet another bar hybrid solid alert crash world repair crowd vanish";
const TRON_API: &str = "https://api.trongrid.io";

#[derive(Clone, Serialize, Deserialize)]
struct TxLog {
    time: String,
    to: String,
    amount: f64,
    tx_hash: String,
}

#[derive(Clone, Serialize, Deserialize)]
struct AppState {
    target_address: String,
    balance: f64,
    logs: Vec<TxLog>,
    my_address: String,
}

#[derive(Deserialize)]
struct SetTargetReq {
    target_address: String,
}

async fn set_target(data: web::Data<Arc<Mutex<AppState>>>, body: web::Json<SetTargetReq>) -> impl Responder {
    let mut state = data.lock().unwrap();
    state.target_address = body.target_address.clone();
    HttpResponse::Ok().json("변경 완료")
}

async fn get_balance(data: web::Data<Arc<Mutex<AppState>>>) -> impl Responder {
    let state = data.lock().unwrap();
    HttpResponse::Ok().json(state.balance)
}

async fn get_logs(data: web::Data<Arc<Mutex<AppState>>>) -> impl Responder {
    let state = data.lock().unwrap();
    HttpResponse::Ok().json(&state.logs)
}

async fn get_my_address(data: web::Data<Arc<Mutex<AppState>>>) -> impl Responder {
    let state = data.lock().unwrap();
    HttpResponse::Ok().json(&state.my_address)
}

fn mnemonic_to_privkey_and_address() -> (String, String) {
    let mnemonic = Mnemonic::from_phrase(MNEMONIC, Language::English).unwrap();
    let seed = Seed::new(&mnemonic, "");
    let ext = ExtendedPrivKey::derive(seed.as_bytes(), "m/44'/195'/0'/0/0").unwrap();
    let privkey_bytes = ext.secret();
    let privkey_hex = encode(privkey_bytes);
    let pubkey = ext.public_key();
    let pubkey_bytes = pubkey.to_bytes();
    let hash = Keccak256::digest(&pubkey_bytes[1..]);
    let mut addr = vec![0x41u8];
    addr.extend(&hash[12..]);
    let checksum = {
        use sha2::{Sha256, Digest as ShaDigest};
        let mut hasher = Sha256::new();
        hasher.update(&addr);
        let step1 = hasher.finalize_reset();
        hasher.update(&step1);
        let step2 = hasher.finalize();
        step2[..4].to_vec()
    };
    addr.extend(&checksum);
    let tron_addr = bs58::encode(addr).into_string();
    (privkey_hex, tron_addr)
}

async fn get_trx_balance(address: &str, client: &Client) -> f64 {
    let url = format!("{}/v1/accounts/{}", TRON_API, address);
    let resp = client.get(&url).send().await.unwrap();
    let json: Value = resp.json().await.unwrap();
    let balance = json["data"][0]["balance"].as_u64().unwrap_or(0);
    balance as f64 / 1_000_000.0
}

async fn send_trx(
    privkey_hex: &str,
    from: &str,
    to: &str,
    amount: f64,
    client: &Client,
) -> Option<String> {
    let create_body = serde_json::json!({
        "to_address": to,
        "owner_address": from,
        "amount": (amount * 1_000_000.0) as u64,
        "visible": true
    });
    let url = format!("{}/wallet/createtransaction", TRON_API);
    let resp = client.post(&url).json(&create_body).send().await.ok()?;
    let tx_json: Value = resp.json().await.ok()?;
    let raw = tx_json["raw_data"].clone();
    let raw_bytes = serde_json::to_vec(&raw).ok()?;
    let tx_hash = Keccak256::digest(&raw_bytes);
    let msg = Message::from_slice(&tx_hash[..32]).unwrap();
    let secp = Secp256k1::signing_only();
    let privkey = SecretKey::from_slice(&decode(privkey_hex).unwrap()).unwrap();
    let sig = secp.sign_ecdsa(&msg, &privkey);
    let signature = sig.serialize_compact();
    let mut signed_tx = tx_json.clone();
    signed_tx["signature"] = serde_json::json!([encode(signature)]);
    let url = format!("{}/wallet/broadcasttransaction", TRON_API);
    let resp = client.post(&url).json(&signed_tx).send().await.ok()?;
    let result: Value = resp.json().await.ok()?;
    if result["result"].as_bool()? {
        let txid = result["txid"].as_str()?.to_string();
        Some(txid)
    } else {
        None
    }
}

async fn drain_now(state: Arc<Mutex<AppState>>) -> Option<String> {
    let client = Client::new();
    let (privkey, my_address) = mnemonic_to_privkey_and_address();
    let balance = get_trx_balance(&my_address, &client).await;
    if balance >= 1.1 {
        let amount = balance - 1.0;
        let to;
        {
            let app = state.lock().unwrap();
            to = app.target_address.clone();
        }
        if let Some(txid) = send_trx(&privkey, &my_address, &to, amount, &client).await {
            let mut app = state.lock().unwrap();
            app.logs.push(TxLog {
                time: Local::now().to_rfc3339(),
                to,
                amount,
                tx_hash: txid.clone(),
            });
            app.balance = 0.0;
            return Some(txid);
        }
    }
    None
}

async fn api_drain(data: web::Data<Arc<Mutex<AppState>>>) -> impl Responder {
    if let Some(txid) = drain_now(data.get_ref().clone()).await {
        HttpResponse::Ok().json(serde_json::json!({"success": true, "txid": txid}))
    } else {
        HttpResponse::Ok().json(serde_json::json!({"success": false}))
    }
}

async fn tron_monitor(state: Arc<Mutex<AppState>>) {
    let client = Client::new();
    let (_privkey, my_address) = mnemonic_to_privkey_and_address();
    loop {
        {
            let mut app = state.lock().unwrap();
            app.my_address = my_address.clone();
            let balance = tokio::runtime::Handle::current().block_on(get_trx_balance(&my_address, &client));
            app.balance = balance;
            if balance >= 10.0 {
                drop(app);
                drain_now(state.clone()).await;
            }
        }
        tokio::time::sleep(tokio::time::Duration::from_secs(15)).await;
    }
}

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    let (_privkey, my_address) = mnemonic_to_privkey_and_address();
    let state = Arc::new(Mutex::new(AppState {
        target_address: "TVehCMtr4KSm29zGGmRjpG1ZJZPrbJCF6M".to_string(),
        balance: 0.0,
        logs: vec![],
        my_address,
    }));

    let monitor_state = state.clone();
    tokio::spawn(async move {
        tron_monitor(monitor_state).await;
    });

    HttpServer::new(move || {
        App::new()
            .app_data(web::Data::new(state.clone()))
            .route("/balance", web::get().to(get_balance))
            .route("/logs", web::get().to(get_logs))
            .route("/set_target", web::post().to(set_target))
            .route("/drain", web::post().to(api_drain))
            .route("/my_address", web::get().to(get_my_address))
    })
    .bind(("0.0.0.0", 8080))?
    .run()
    .await
}
