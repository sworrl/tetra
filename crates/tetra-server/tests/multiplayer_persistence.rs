use futures_util::{SinkExt, StreamExt};
use std::time::Duration;
use tetra_core::{
    derive_account_id, derive_auth_key, generate_phrase, phrase_to_string, ChunkCoord, ClientMsg,
    Disposition, Face, ItemKind, RecipeId, RegionChoice, ServerMsg, StructureKind,
};
use tetra_server::{build_router, spawn_tick_loop, AppState, ServerConfig};
use tokio::net::TcpListener;
use tokio_tungstenite::{connect_async, tungstenite::Message};

async fn recv_msg(
    rx: &mut futures_util::stream::SplitStream<
        tokio_tungstenite::WebSocketStream<
            tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
        >,
    >,
) -> ServerMsg {
    tokio::time::timeout(Duration::from_secs(5), async {
        while let Some(Ok(frame)) = rx.next().await {
            if let Message::Text(t) = frame {
                if let Ok(m) = serde_json::from_str::<ServerMsg>(&t) {
                    return m;
                }
            }
        }
        panic!("ws stream closed unexpectedly");
    })
    .await
    .expect("timed out waiting for server message")
}

#[tokio::test]
async fn multiplayer_live_broadcast_and_sqlite_restart_persistence() {
    let temp_db = std::env::temp_dir().join(format!(
        "tetra_test_{}.db",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let db_str = temp_db.to_string_lossy().to_string();

    let cfg = ServerConfig {
        bind_addr: "127.0.0.1:0".into(),
        world_seed: 4207374,
        db_path: db_str.clone(),
        day_time_scale: 3.0,
        dev_mode: true,
        web_dir: None,
        admin_bind_addr: None,
        admin_pubkey_hex: None,
        admin_device_id: None,
    };

    // Phase 1: Start server, connect Client A and Client B.
    let state1 = AppState::init(cfg.clone()).unwrap();
    let tick1 = spawn_tick_loop(state1.clone());
    let listener1 = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr1 = listener1.local_addr().unwrap();
    let srv1 = tokio::spawn(async move {
        axum::serve(listener1, build_router(state1)).await.unwrap();
    });

    let url1 = format!("ws://{addr1}/ws");
    let (ws_a, _) = connect_async(&url1).await.unwrap();
    let (mut tx_a, mut rx_a) = ws_a.split();
    let (ws_b, _) = connect_async(&url1).await.unwrap();
    let (mut tx_b, mut rx_b) = ws_b.split();

    tx_a.send(Message::Text(
        serde_json::to_string(&ClientMsg::Join {
            name: "Alice".into(),
            region: RegionChoice::MolstadtOutskirts,
            disposition: Disposition::Analytical,
            account_id: None,
            auth_key_hex: None,
            appearance: None,
        })
        .unwrap()
        .into(),
    ))
    .await
    .unwrap();

    let alice_char = loop {
        if let ServerMsg::Welcome { character, .. } = recv_msg(&mut rx_a).await {
            break character;
        }
    };

    tx_b.send(Message::Text(
        serde_json::to_string(&ClientMsg::Join {
            name: "Bob".into(),
            region: RegionChoice::MolstadtOutskirts,
            disposition: Disposition::Compassionate,
            account_id: None,
            auth_key_hex: None,
            appearance: None,
        })
        .unwrap()
        .into(),
    ))
    .await
    .unwrap();

    loop {
        if let ServerMsg::Welcome { .. } = recv_msg(&mut rx_b).await {
            break;
        }
    }

    // Alice places a LanternPost and deforms terrain near her spawn chunk.
    let target_chunk = alice_char.pos.chunk_coord();
    let (lx, lz) = ChunkCoord::local_tile(alice_char.pos.x, alice_char.pos.z);

    tx_a.send(Message::Text(
        serde_json::to_string(&ClientMsg::PlaceEdit {
            coord: target_chunk,
            lx,
            lz,
            kind: StructureKind::LanternPost,
        })
        .unwrap()
        .into(),
    ))
    .await
    .unwrap();

    tx_a.send(Message::Text(
        serde_json::to_string(&ClientMsg::DeformTerrain {
            coord: target_chunk,
            lx,
            lz,
            dh: -1.5,
        })
        .unwrap()
        .into(),
    ))
    .await
    .unwrap();

    // Alice crafts an Electrolyte Brew and consumes it.
    tx_a.send(Message::Text(
        serde_json::to_string(&ClientMsg::Craft {
            recipe: RecipeId::ElectrolyteBrew,
        })
        .unwrap()
        .into(),
    ))
    .await
    .unwrap();
    tx_a.send(Message::Text(
        serde_json::to_string(&ClientMsg::UseItem {
            item: ItemKind::ElectrolyteBrew,
        })
        .unwrap()
        .into(),
    ))
    .await
    .unwrap();

    // Bob must receive both the live LanternPost patch and TerrainDeformed event.
    let mut got_patch = false;
    let mut got_deform = false;
    for _ in 0..30 {
        match recv_msg(&mut rx_b).await {
            ServerMsg::ChunkPatched { coord, edit, .. }
                if coord == target_chunk && matches!(edit.kind, StructureKind::LanternPost) =>
            {
                got_patch = true;
            }
            ServerMsg::TerrainDeformed { coord, deform, .. }
                if coord == target_chunk && (deform.dh + 1.5).abs() < 1e-4 =>
            {
                got_deform = true;
            }
            _ => {}
        }
        if got_patch && got_deform {
            break;
        }
    }
    assert!(got_patch, "Client B did not receive live ChunkPatched");
    assert!(got_deform, "Client B did not receive live TerrainDeformed");

    drop(tx_a);
    drop(rx_a);
    drop(tx_b);
    drop(rx_b);
    tick1.abort();
    srv1.abort();

    // Phase 2: Restart server against the exact same SQLite DB and connect Client C.
    let state2 = AppState::init(cfg).unwrap();
    let tick2 = spawn_tick_loop(state2.clone());
    let listener2 = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr2 = listener2.local_addr().unwrap();
    let srv2 = tokio::spawn(async move {
        axum::serve(listener2, build_router(state2)).await.unwrap();
    });

    let url2 = format!("ws://{addr2}/ws");
    let (ws_c, _) = connect_async(&url2).await.unwrap();
    let (mut tx_c, mut rx_c) = ws_c.split();

    tx_c.send(Message::Text(
        serde_json::to_string(&ClientMsg::Join {
            name: "Charlie".into(),
            region: RegionChoice::MolstadtOutskirts,
            disposition: Disposition::Ambitious,
            account_id: None,
            auth_key_hex: None,
            appearance: None,
        })
        .unwrap()
        .into(),
    ))
    .await
    .unwrap();

    // Move Charlie to Alice's target chunk so ChunkSync streams that chunk's persisted delta.
    let (tx_world, tz_world) = target_chunk.tile_world_center(lx, lz);
    tx_c.send(Message::Text(
        serde_json::to_string(&ClientMsg::Move {
            pos: tetra_core::WorldPos::new(Face::Innangaard, tx_world, 0.0, tz_world),
            yaw: 0.0,
        })
        .unwrap()
        .into(),
    ))
    .await
    .unwrap();

    let mut persisted_ok = false;
    for _ in 0..30 {
        if let ServerMsg::ChunkSync { delta } = recv_msg(&mut rx_c).await {
            if delta.coord == target_chunk
                && delta
                    .edits
                    .iter()
                    .any(|e| matches!(e.kind, StructureKind::LanternPost))
                && (delta.height_offset_at(lx, lz) + 1.5).abs() < 1e-4
            {
                persisted_ok = true;
                break;
            }
        }
    }
    assert!(persisted_ok, "Persisted LanternPost + TerrainDeform not synced after restart");

    tick2.abort();
    srv2.abort();
    let _ = std::fs::remove_file(&temp_db);
    let _ = std::fs::remove_file(format!("{db_str}-wal"));
    let _ = std::fs::remove_file(format!("{db_str}-shm"));
}

#[tokio::test]
async fn zero_pii_12_word_recovery_across_devices_and_rejects_wrong_key() {
    let cfg = ServerConfig {
        bind_addr: "127.0.0.1:0".into(),
        world_seed: 4207374,
        db_path: ":memory:".into(),
        day_time_scale: 3.0,
        dev_mode: true,
        web_dir: None,
        admin_bind_addr: None,
        admin_pubkey_hex: None,
        admin_device_id: None,
    };

    let state = AppState::init(cfg).unwrap();
    let tick = spawn_tick_loop(state.clone());
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let srv = tokio::spawn(async move {
        axum::serve(listener, build_router(state)).await.unwrap();
    });

    let phrase = phrase_to_string(&generate_phrase([10, 20, 30, 40, 50, 60, 70, 80, 90, 100, 110, 120]));
    let account_id = derive_account_id(&phrase);
    let auth_key = derive_auth_key(&phrase);

    // Device 1 joins with 12-word derived identity
    let url = format!("ws://{addr}/ws");
    let (ws1, _) = connect_async(&url).await.unwrap();
    let (mut tx1, mut rx1) = ws1.split();
    tx1.send(Message::Text(
        serde_json::to_string(&ClientMsg::Join {
            name: "DeviceOne".into(),
            region: RegionChoice::LowerThird,
            disposition: Disposition::Mystic,
            account_id: Some(account_id.clone()),
            auth_key_hex: Some(auth_key.clone()),
            appearance: None,
        })
        .unwrap()
        .into(),
    ))
    .await
    .unwrap();

    let char1 = loop {
        if let ServerMsg::Welcome { character, .. } = recv_msg(&mut rx1).await {
            break character;
        }
    };
    drop(tx1);
    drop(rx1);
    tokio::time::sleep(Duration::from_millis(50)).await;

    // Device 2 with wrong auth_key for same account_id must be rejected
    let (ws_bad, _) = connect_async(&url).await.unwrap();
    let (mut tx_bad, mut rx_bad) = ws_bad.split();
    tx_bad
        .send(Message::Text(
            serde_json::to_string(&ClientMsg::Join {
                name: "Spoofer".into(),
                region: RegionChoice::LowerThird,
                disposition: Disposition::Defiant,
                account_id: Some(account_id.clone()),
                auth_key_hex: Some("0".repeat(64)),
                appearance: None,
            })
            .unwrap()
            .into(),
        ))
        .await
        .unwrap();
    let bad_resp = recv_msg(&mut rx_bad).await;
    assert!(matches!(bad_resp, ServerMsg::Error { .. }));

    // Device 2 with matching 12-word phrase recovers exact same character ID even with a different handle
    let (ws2, _) = connect_async(&url).await.unwrap();
    let (mut tx2, mut rx2) = ws2.split();
    tx2.send(Message::Text(
        serde_json::to_string(&ClientMsg::Join {
            name: "DeviceTwo".into(),
            region: RegionChoice::ChasmaFrontier,
            disposition: Disposition::Ambitious,
            account_id: Some(account_id),
            auth_key_hex: Some(auth_key),
            appearance: None,
        })
        .unwrap()
        .into(),
    ))
    .await
    .unwrap();
    let char2 = loop {
        if let ServerMsg::Welcome { character, .. } = recv_msg(&mut rx2).await {
            break character;
        }
    };
    assert_eq!(char1.id, char2.id);

    tick.abort();
    srv.abort();
}

#[tokio::test]
async fn admin_api_auth_and_world_controls() {
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use ed25519_dalek::{Signer, SigningKey};
    use std::time::{SystemTime, UNIX_EPOCH};
    use tetra_core::{
        admin_canonical_message, HEADER_ADMIN_DEVICE, HEADER_ADMIN_NONCE, HEADER_ADMIN_SIGNATURE,
        HEADER_ADMIN_TIMESTAMP,
    };
    use tetra_server::build_admin_router;
    use tower::ServiceExt;

    let signing_key = SigningKey::from_bytes(&[7u8; 32]);
    let pubkey_hex = hex::encode(signing_key.verifying_key().to_bytes());
    let device_id = "tetra-pc-testdevice1".to_string();

    let cfg = ServerConfig {
        bind_addr: "127.0.0.1:0".into(),
        world_seed: 4207374,
        db_path: ":memory:".into(),
        day_time_scale: 3.0,
        dev_mode: true,
        web_dir: None,
        admin_bind_addr: Some("127.0.0.1:0".into()),
        admin_pubkey_hex: Some(pubkey_hex),
        admin_device_id: Some(device_id.clone()),
    };

    let state = AppState::init(cfg).unwrap();
    let public_app = build_router(state.clone());
    let admin_app = build_admin_router(state.clone());

    // Public router MUST NOT expose /admin or /api/admin/overview (404)
    let pub_admin_html = public_app
        .clone()
        .oneshot(Request::builder().uri("/admin").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(pub_admin_html.status(), StatusCode::NOT_FOUND);

    let pub_admin_api = public_app
        .oneshot(
            Request::builder()
                .uri("/api/admin/overview")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(pub_admin_api.status(), StatusCode::NOT_FOUND);

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;

    let sign_req = |method: &str, path: &str, ts: i64, nonce: &str, body: &[u8], dev: &str| {
        let msg = admin_canonical_message(method, path, ts, nonce, body);
        let sig = signing_key.sign(&msg);
        Request::builder()
            .method(method)
            .uri(path)
            .header(HEADER_ADMIN_DEVICE, dev)
            .header(HEADER_ADMIN_TIMESTAMP, ts.to_string())
            .header(HEADER_ADMIN_NONCE, nonce)
            .header(HEADER_ADMIN_SIGNATURE, hex::encode(sig.to_bytes()))
            .header("content-type", "application/json")
            .body(Body::from(body.to_vec()))
            .unwrap()
    };

    // 1. Unsigned -> 401
    let res_unauth = admin_app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/admin/overview")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_unauth.status(), StatusCode::UNAUTHORIZED);

    // 2. Wrong device -> 401
    let res_wrong_dev = admin_app
        .clone()
        .oneshot(sign_req(
            "GET",
            "/api/admin/overview",
            now,
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            b"",
            "tetra-pc-wrongdevice",
        ))
        .await
        .unwrap();
    assert_eq!(res_wrong_dev.status(), StatusCode::UNAUTHORIZED);

    // 3. Expired timestamp -> 401
    let res_expired = admin_app
        .clone()
        .oneshot(sign_req(
            "GET",
            "/api/admin/overview",
            now - 120,
            "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            b"",
            &device_id,
        ))
        .await
        .unwrap();
    assert_eq!(res_expired.status(), StatusCode::UNAUTHORIZED);

    // 4. Tampered body (signature computed over different body) -> 401
    let tampered_msg = admin_canonical_message(
        "POST",
        "/api/admin/clock",
        now,
        "cccccccccccccccccccccccccccccccc",
        br#"{"day_time_scale":2.0}"#,
    );
    let tampered_sig = signing_key.sign(&tampered_msg);
    let res_tampered = admin_app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/admin/clock")
                .header(HEADER_ADMIN_DEVICE, &device_id)
                .header(HEADER_ADMIN_TIMESTAMP, now.to_string())
                .header(HEADER_ADMIN_NONCE, "cccccccccccccccccccccccccccccccc")
                .header(HEADER_ADMIN_SIGNATURE, hex::encode(tampered_sig.to_bytes()))
                .header("content-type", "application/json")
                .body(Body::from(br#"{"day_time_scale":999.0}"#.to_vec()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_tampered.status(), StatusCode::UNAUTHORIZED);

    // 5. Valid signed GET /api/admin/overview -> 200
    let nonce_ok = "dddddddddddddddddddddddddddddddd";
    let res_ok = admin_app
        .clone()
        .oneshot(sign_req(
            "GET",
            "/api/admin/overview",
            now,
            nonce_ok,
            b"",
            &device_id,
        ))
        .await
        .unwrap();
    assert_eq!(res_ok.status(), StatusCode::OK);

    // 6. Replay same nonce -> 401
    let res_replay = admin_app
        .clone()
        .oneshot(sign_req(
            "GET",
            "/api/admin/overview",
            now,
            nonce_ok,
            b"",
            &device_id,
        ))
        .await
        .unwrap();
    assert_eq!(res_replay.status(), StatusCode::UNAUTHORIZED);

    // 7. Valid signed POST /api/admin/clock -> 200 & applies updates
    let clock_body = br#"{"season_override":"Morker","weather_override":"ColdMist","day_time_scale":12.0}"#;
    let res_clock = admin_app
        .oneshot(sign_req(
            "POST",
            "/api/admin/clock",
            now,
            "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee",
            clock_body,
            &device_id,
        ))
        .await
        .unwrap();
    assert_eq!(res_clock.status(), StatusCode::OK);

    let clock = *state.clock.read().await;
    assert_eq!(clock.season(), tetra_core::Season::Morker);
    assert!((clock.config.day_time_scale - 12.0).abs() < 1e-6);
    assert_eq!(
        state.weather.read().await.effective_kind(),
        tetra_core::WeatherKind::ColdMist
    );
}

#[tokio::test]
async fn public_status_endpoint_is_verbose_and_redacts_sensitive_fields() {
    use axum::body::{to_bytes, Body};
    use axum::http::{header, Request, StatusCode};
    use tetra_server::refresh_public_status;
    use tower::ServiceExt;

    let cfg = ServerConfig {
        bind_addr: "127.0.0.1:0".into(),
        world_seed: 4207374,
        db_path: ":memory:".into(),
        day_time_scale: 3.0,
        dev_mode: true,
        web_dir: None,
        admin_bind_addr: None,
        admin_pubkey_hex: None,
        admin_device_id: None,
    };

    let state = AppState::init(cfg).unwrap();
    let app = build_router(state.clone());

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let srv_state = state.clone();
    let srv = tokio::spawn(async move {
        axum::serve(listener, build_router(srv_state)).await.unwrap();
    });

    let phrase =
        phrase_to_string(&generate_phrase([11, 22, 33, 44, 55, 66, 77, 88, 99, 101, 111, 121]));
    let account_id = derive_account_id(&phrase);
    let auth_key = derive_auth_key(&phrase);

    let url = format!("ws://{addr}/ws");
    let (ws, _) = connect_async(&url).await.unwrap();
    let (mut tx, mut rx) = ws.split();

    tx.send(Message::Text(
        serde_json::to_string(&ClientMsg::Join {
            name: "<script>\u{202E}Astrid\x07".into(),
            region: RegionChoice::MolstadtOutskirts,
            disposition: Disposition::Analytical,
            account_id: Some(account_id.clone()),
            auth_key_hex: Some(auth_key.clone()),
            appearance: None,
        })
        .unwrap()
        .into(),
    ))
    .await
    .unwrap();

    let joined_char = loop {
        if let ServerMsg::Welcome { character, .. } = recv_msg(&mut rx).await {
            break character;
        }
    };

    let target_chunk = joined_char.pos.chunk_coord();
    let (lx, lz) = ChunkCoord::local_tile(joined_char.pos.x, joined_char.pos.z);
    tx.send(Message::Text(
        serde_json::to_string(&ClientMsg::PlaceEdit {
            coord: target_chunk,
            lx,
            lz,
            kind: StructureKind::LanternPost,
        })
        .unwrap()
        .into(),
    ))
    .await
    .unwrap();

    loop {
        if let ServerMsg::ChunkPatched { .. } = recv_msg(&mut rx).await {
            break;
        }
    }

    refresh_public_status(&state, true).await;

    // 1. Allowed origin gets verbose status without PII/coords
    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/status")
                .header(header::ORIGIN, "https://tetra.falcontechnix.com")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(
        resp.headers()
            .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            .and_then(|v| v.to_str().ok()),
        Some("https://tetra.falcontechnix.com")
    );

    let body_bytes = to_bytes(resp.into_body(), 1024 * 1024).await.unwrap();
    let raw_json = String::from_utf8(body_bytes.to_vec()).unwrap();
    assert!(!raw_json.contains(&account_id));
    assert!(!raw_json.contains(&auth_key));
    assert!(!raw_json.contains(&joined_char.id));
    assert!(!raw_json.contains("\"home_pos\""));
    assert!(!raw_json.contains("\"salt_hex\""));
    assert!(!raw_json.contains("\"verifier_hash\""));
    assert!(!raw_json.contains("\"x\":"));
    assert!(!raw_json.contains("\"z\":"));
    assert!(!raw_json.contains('\u{202E}'));
    assert!(!raw_json.contains('\x07'));

    let parsed: serde_json::Value = serde_json::from_str(&raw_json).unwrap();
    assert_eq!(parsed["online_players"].as_array().unwrap().len(), 1);
    let p0 = &parsed["online_players"][0];
    assert_eq!(p0["name"].as_str().unwrap(), "<script>Astrid");
    assert!(p0["district"].as_str().is_some());
    assert!(p0["health_pct"].as_f64().is_some());
    assert!(p0["slope_deg"].as_f64().is_some());
    assert_eq!(parsed["faces"].as_array().unwrap().len(), 4);
    assert!(!parsed["npcs"].as_array().unwrap().is_empty());
    assert!(parsed["world_ops"]["structures_total"].as_u64().unwrap() >= 1);

    // 2. Disallowed CORS origin is not reflected or wildcarded
    let bad_cors = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/status")
                .header(header::ORIGIN, "https://evil.example")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad_cors.status(), StatusCode::OK);
    let acao = bad_cors
        .headers()
        .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
        .and_then(|v| v.to_str().ok());
    assert!(acao.is_none());

    // 3. Public router keeps /admin routes disabled (404)
    let admin_html = app
        .clone()
        .oneshot(Request::builder().uri("/admin").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(admin_html.status(), StatusCode::NOT_FOUND);

    let admin_api = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/admin/overview")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(admin_api.status(), StatusCode::NOT_FOUND);

    // 4. Rate limiter trips 429 when bursting >60 requests from one IP
    let mut got_429 = false;
    for _ in 0..65 {
        let r = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/status")
                    .header("cf-connecting-ip", "203.0.113.77")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        if r.status() == StatusCode::TOO_MANY_REQUESTS {
            got_429 = true;
            break;
        }
    }
    assert!(got_429, "Expected rate limiter to return 429 on burst");

    drop(tx);
    drop(rx);
    srv.abort();
}
