//! Property-based & fuzz robustness tests for `lumap-control` OSC, Web Remote, Lab, and MCP parsers.
#![allow(clippy::unwrap_used, clippy::too_many_lines)]

use lumap_control::{lab, mcp, translate, web};
use proptest::prelude::*;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn untrusted_udp_osc_packets_never_panic(bytes in prop::collection::vec(any::<u8>(), 0..512)) {
        if let Ok((_, pkt)) = rosc::decoder::decode_udp(&bytes) {
            let _ = translate(&pkt);
        }
    }

    #[test]
    fn arbitrary_web_lab_and_mcp_payloads_never_panic(
        method in prop_oneof![Just("GET"), Just("POST"), Just("DELETE"), Just("PUT")],
        path in prop_oneof![
            Just("/api/state".to_string()),
            Just("/api/param".to_string()),
            Just("/api/companion/move".to_string()),
            Just("/api/companion/say".to_string()),
            Just("/api/companion/avatar_rig".to_string()),
            Just("/api/ambient/style_pack".to_string()),
            Just("/lab/state".to_string()),
            Just("/lab/act".to_string()),
            Just("/lab/ambient/lint".to_string()),
            Just("/lab/glare_check".to_string()),
            Just("/lab/follows_move".to_string()),
            ".{0,48}"
        ],
        body in ".{0,256}",
    ) {
        let snap = web::RemoteState::default();
        let _ = web::route(method, &path, &body, &snap);
        let _ = web::commands(method, &path, &body);
        let _ = lab::route(method, &path, body.as_bytes());
        let _ = mcp::handle_json_rpc_pure(&body, &snap, None);
    }
}
