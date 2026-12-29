#![allow(clippy::unwrap_used)]

use super::*;

const SAMPLE_INTERFACES: &str = "\
There are 2 interfaces on the system:

    Name                   : Wi-Fi
    Description            : Intel(R) Wi-Fi 6 AX200
    State                  : connected
    SSID                   : StudioPhoneAP

    Name                   : Wi-Fi 2
    Description            : TP-Link USB Wi-Fi Adapter
    State                  : disconnected
";

const SAMPLE_NETWORKS: &str = "\
Interface name : Wi-Fi 2
There are 4 networks currently visible.

SSID 1 : HomeWifi
    Network type            : Infrastructure
    Authentication          : WPA2-Personal
    Encryption              : CCMP
    Signal                  : 90%

SSID 2 : ActionCam_7B12
    Authentication          : Open
    Encryption              : None
    BSSID 1                 : aa:bb:cc:dd:ee:01
         Signal             : 88%

SSID 3 : Sightline_02
    BSSID 1                 : aa:bb:cc:dd:ee:02
         Signal             : 64%

SSID 4 : ZC_M11_0123456789ab
    Network type            : Infrastructure
    Authentication          : WPA2-Personal
    Encryption              : CCMP
    BSSID 1                 : 02:00:00:00:00:01
         Signal             : 45%
    BSSID 2                 : 02:00:00:00:00:02
         Signal             : 94%
";

#[test]
fn parses_netsh_interfaces_and_actioncam_networks() {
    let ifaces = parse_netsh_interfaces(SAMPLE_INTERFACES);
    assert_eq!(ifaces.len(), 2);
    assert_eq!(ifaces[0].name, "Wi-Fi");
    assert_eq!(ifaces[0].ssid.as_deref(), Some("StudioPhoneAP"));
    assert_eq!(ifaces[0].gateway, None);
    assert_eq!(ifaces[1].name, "Wi-Fi 2");
    assert_eq!(ifaces[1].state, "disconnected");

    let nets = parse_netsh_networks(SAMPLE_NETWORKS);
    assert_eq!(nets.len(), 2);
    assert_eq!(nets[0].ssid, "ActionCam_7B12");
    assert_eq!(nets[0].signal_percent, 88);
    assert_eq!(nets[1].ssid, "Sightline_02");
    assert_eq!(nets[1].signal_percent, 64);
}

#[test]
fn parses_all_networks_with_hints_auth_and_strongest_bssid_dedup() {
    let all = parse_all_netsh_networks(SAMPLE_NETWORKS);
    assert_eq!(all.len(), 4);

    assert_eq!(all[0].ssid, "HomeWifi");
    assert_eq!(all[0].hint, CameraSsidHint::Other);
    assert_eq!(all[0].auth, WifiAuth::Wpa2);
    assert_eq!(all[0].signal_percent, 90);

    assert_eq!(all[1].ssid, "ActionCam_7B12");
    assert_eq!(all[1].hint, CameraSsidHint::Generalplus);
    assert_eq!(all[1].auth, WifiAuth::Open);

    assert_eq!(all[3].ssid, "ZC_M11_0123456789ab");
    assert_eq!(all[3].hint, CameraSsidHint::BodyOrActionCam);
    assert_eq!(all[3].auth, WifiAuth::Wpa2);
    assert_eq!(all[3].signal_percent, 94);
    assert_eq!(all[3].bssid.as_deref(), Some("02:00:00:00:00:02"));
}

#[test]
fn deduplicates_same_ssid_across_interfaces_and_skips_hidden_ssids() {
    let multi_iface = "\
Interface name : Wi-Fi
SSID 1 :
    Authentication          : Open
    Signal                  : 50%

SSID 2 : ZC_M11_0123456789ab
    Authentifizierung       : WPA2-Personal
    BSSID 1                 : aa:bb:cc:dd:ee:11
         Signal             : 52%

Interface name : Wi-Fi 2
SSID 1 : ZC_M11_0123456789ab
    BSSID 1                 : aa:bb:cc:dd:ee:11
         Signal             : 87%

SSID 2 : Tapo_Cam_Living
    Authentication          : WPA3-Personal
    BSSID 1                 : 11:22:33:44:55:66
         Signal             : 73%
";
    let nets = parse_all_netsh_networks(multi_iface);
    assert_eq!(nets.len(), 2);
    assert_eq!(nets[0].ssid, "ZC_M11_0123456789ab");
    assert_eq!(nets[0].signal_percent, 87);
    assert_eq!(nets[0].auth, WifiAuth::Wpa2);
    assert_eq!(nets[1].ssid, "Tapo_Cam_Living");
    assert_eq!(nets[1].hint, CameraSsidHint::IpCamera);
    assert_eq!(nets[1].auth, WifiAuth::Wpa3);
}

#[test]
fn classifies_camera_ssids_across_brands() {
    assert_eq!(
        classify_camera_ssid("ActionCam_4F1A"),
        CameraSsidHint::Generalplus
    );
    assert_eq!(
        classify_camera_ssid("sightline_01"),
        CameraSsidHint::Generalplus
    );
    assert_eq!(
        classify_camera_ssid("ZC_M11_0123456789ab"),
        CameraSsidHint::BodyOrActionCam
    );
    assert_eq!(
        classify_camera_ssid("Novatek_96660"),
        CameraSsidHint::BodyOrActionCam
    );
    assert_eq!(
        classify_camera_ssid("SJCAM_SJ4000"),
        CameraSsidHint::BodyOrActionCam
    );
    assert_eq!(
        classify_camera_ssid("Viidure_Dash"),
        CameraSsidHint::BodyOrActionCam
    );
    assert_eq!(
        classify_camera_ssid("Action_Pro_4K"),
        CameraSsidHint::BodyOrActionCam
    );
    assert_eq!(classify_camera_ssid("IPC_Garage"), CameraSsidHint::IpCamera);
    assert_eq!(classify_camera_ssid("Reolink_E1"), CameraSsidHint::IpCamera);
    assert_eq!(classify_camera_ssid("HomeWifi"), CameraSsidHint::Other);
    assert_eq!(classify_camera_ssid(""), CameraSsidHint::Other);
}

#[test]
fn advisor_picks_spare_adapter_and_refuses_main_camera_adapter() {
    let ifaces = parse_netsh_interfaces(SAMPLE_INTERFACES);
    let advice = advise_adapter(&ifaces, Some("StudioPhoneAP"), Some("Wi-Fi"), &[]).unwrap();
    assert_eq!(advice.adapter_name, "Wi-Fi 2");
    assert!(!advice.carries_main_camera);
    assert!(!advice.carries_internet);
    assert!(advice.allowed);

    let main_only = vec![ifaces[0].clone()];
    let err = advise_adapter(&main_only, Some("StudioPhoneAP"), Some("Wi-Fi"), &[]).unwrap_err();
    assert!(err.contains("Main camera"));
    assert!(err.contains("join it in Windows yourself"));
}

#[test]
fn a_join_says_what_it_cuts_off_and_never_takes_the_only_adapter() {
    let one = parse_netsh_interfaces(
        "    Name                   : Wi-Fi\n    State                  : connected\n    SSID                   : HomeNet\n",
    );
    let plan = plan_join(&one, &[]);
    assert_eq!(plan.adapter, None, "no join is offered on the only adapter");
    assert!(plan.second_adapter);
    assert!(plan.advice.contains("phone remote"), "{}", plan.advice);
    assert!(plan.advice.contains("\"HomeNet\""), "{}", plan.advice);
    assert!(plan.advice.contains("second USB Wi-Fi adapter"));

    let two = parse_netsh_interfaces(SAMPLE_INTERFACES);
    let plan = plan_join(&two, &[]);
    assert_eq!(plan.adapter.as_deref(), Some("Wi-Fi 2"));
    assert_eq!(plan.cuts_off, None);
    assert!(!plan.second_adapter);

    let mut busy = two.clone();
    busy[1].state = "connected".into();
    busy[1].ssid = Some("Office".into());
    let plan = plan_join(&busy, &[]);
    assert_eq!(plan.adapter.as_deref(), Some("Wi-Fi 2"));
    let cut = plan.cuts_off.unwrap();
    assert!(
        cut.contains("\"Office\"") && cut.contains("internet"),
        "{cut}"
    );

    let plan = plan_join(&two, &["Wi-Fi 2".into()]);
    assert_eq!(plan.adapter, None);
    assert!(plan.second_adapter);

    let plan = plan_join(&[], &[]);
    assert_eq!(plan.adapter, None);
    assert!(
        plan.advice.contains("No spare Wi-Fi adapter"),
        "{}",
        plan.advice
    );
    for p in [plan_join(&one, &[]), plan_join(&busy, &[])] {
        assert!(p.advice.is_ascii());
        assert_eq!(p.joined, None);
    }
}

#[test]
fn an_adapter_already_on_the_camera_s_network_is_not_offered_a_join() {
    let on_camera = parse_netsh_interfaces(
        "    Name                   : WiFi\n    State                  : connected\n    SSID                   : ActionCam_ba9876543210\n",
    );
    let plan = plan_join(&on_camera, &[]);
    assert_eq!(plan.joined.as_deref(), Some("ActionCam_ba9876543210"));
    assert_eq!(plan.adapter, None, "nothing to join");
    assert_eq!(plan.cuts_off, None);
    assert!(plan.advice.contains("already"), "{}", plan.advice);
    assert!(plan.advice.contains("out of reach"), "{}", plan.advice);
    assert!(!plan.advice.contains("dedicated"), "{}", plan.advice);
    assert!(plan.second_adapter);
    assert!(plan.advice.is_ascii());

    let mut two = parse_netsh_interfaces(SAMPLE_INTERFACES);
    two[1].state = "connected".into();
    two[1].ssid = Some("Sightline_0A1B".into());
    let plan = plan_join(&two, &[]);
    assert_eq!(plan.joined.as_deref(), Some("Sightline_0A1B"));
    assert_eq!(plan.adapter, None);
    assert!(!plan.second_adapter);
    assert!(
        plan.advice.contains("keeps the internet"),
        "{}",
        plan.advice
    );
}

#[test]
fn generalized_plan_recognizes_bodycam_and_selected_ssid_with_gateway() {
    let mut adapters = parse_netsh_interfaces(SAMPLE_INTERFACES);
    adapters[1].state = "connected".into();
    adapters[1].ssid = Some("ZC_M11_0123456789ab".into());
    adapters[1].ipv4 = Some(Ipv4Addr::new(192, 168, 169, 2));
    adapters[1].gateway = Some(Ipv4Addr::new(192, 168, 169, 1));

    let plan = plan_wifi_join(&adapters, &[], None, is_camera_like_ssid);
    assert_eq!(plan.joined.as_deref(), Some("ZC_M11_0123456789ab"));
    assert_eq!(plan.adapter, None);
    assert!(!plan.second_adapter);
    assert!(
        plan.advice.contains("gateway 192.168.169.1"),
        "{}",
        plan.advice
    );

    adapters[1].ssid = Some("CustomCameraAP".into());
    adapters[1].gateway = None;
    let plan = plan_wifi_join(&adapters, &[], Some("CustomCameraAP"), is_camera_like_ssid);
    assert_eq!(plan.joined.as_deref(), Some("CustomCameraAP"));
    assert!(
        plan.advice.contains("gateway 192.168.169.1"),
        "{}",
        plan.advice
    );
}

const ADDRESSES: &str = "
Configuration for interface \"Ethernet\"
    DHCP enabled:                         Yes
    Default Gateway:                      10.0.0.1
    InterfaceMetric:                      25

Konfiguration der Schnittstelle \"Wi-Fi\"
    DHCP aktiviert:                       Ja
    IP-Adresse:                           192.168.100.20
    Subnetzpraefix:                       192.168.100.0/24 (Maske 255.255.255.0)
    Standardgateway:                      192.168.100.1

Configuration for interface \"Wi-Fi 2\"
    DHCP enabled:                         Yes
    IP Address:                           192.168.100.21
    Subnet Prefix:                        192.168.100.0/24 (mask 255.255.255.0)
    InterfaceMetric:                      35

Configuration de l'interface \"Wi-Fi 3\"
    DHCP activé :                         Oui
    Adresse IP :                          192.168.169.2
    Préfixe de sous-réseau :              192.168.169.0/24 (masque 255.255.255.0)
    Passerelle par défaut :               192.168.169.1
    Gateway Metric:                       0
";

#[test]
fn parses_localized_addresses_and_default_gateways() {
    let all = parse_netsh_interface_addresses(ADDRESSES);
    assert_eq!(all.len(), 4);
    assert_eq!(all[0].0, "Ethernet");
    assert_eq!(all[0].1.ipv4, None);
    assert_eq!(all[0].1.gateway, Some(Ipv4Addr::new(10, 0, 0, 1)));

    assert_eq!(all[1].0, "Wi-Fi");
    assert_eq!(all[1].1.ipv4, Some(Ipv4Addr::new(192, 168, 100, 20)));
    assert_eq!(all[1].1.gateway, Some(Ipv4Addr::new(192, 168, 100, 1)));

    assert_eq!(all[2].0, "Wi-Fi 2");
    assert_eq!(all[2].1.ipv4, Some(Ipv4Addr::new(192, 168, 100, 21)));
    assert_eq!(all[2].1.gateway, None);

    assert_eq!(all[3].0, "Wi-Fi 3");
    assert_eq!(all[3].1.ipv4, Some(Ipv4Addr::new(192, 168, 169, 2)));
    assert_eq!(all[3].1.gateway, Some(Ipv4Addr::new(192, 168, 169, 1)));

    let adapters = vec![
        WifiAdapter {
            name: "Wi-Fi 2".into(),
            description: String::new(),
            state: "connected".into(),
            ssid: Some("ActionCam_1".into()),
            ipv4: Some(Ipv4Addr::new(192, 168, 100, 21)),
            gateway: None,
        },
        WifiAdapter {
            name: "Wi-Fi 3".into(),
            description: String::new(),
            state: "connected".into(),
            ssid: Some("ZC_M11_1065".into()),
            ipv4: Some(Ipv4Addr::new(192, 168, 169, 2)),
            gateway: Some(Ipv4Addr::new(192, 168, 169, 1)),
        },
        WifiAdapter {
            name: "Wi-Fi 4".into(),
            description: String::new(),
            state: "connected".into(),
            ssid: Some("Broken".into()),
            ipv4: Some(Ipv4Addr::new(169, 254, 12, 5)),
            gateway: None,
        },
    ];
    assert_eq!(
        camera_gateway_for(&adapters, "Wi-Fi 2"),
        Some(Ipv4Addr::new(192, 168, 100, 1))
    );
    assert_eq!(
        camera_gateway_for(&adapters, "Wi-Fi 3"),
        Some(Ipv4Addr::new(192, 168, 169, 1))
    );
    assert_eq!(camera_gateway_for(&adapters, "Wi-Fi 4"), None);
    assert_eq!(camera_gateway_for(&adapters, "Missing"), None);
}

#[test]
fn two_joined_adapters_give_two_cameras_and_only_same_gateway_ip_conflicts() {
    let addresses = parse_netsh_addresses(ADDRESSES);
    let (first, second, third) = (
        Ipv4Addr::new(192, 168, 100, 20),
        Ipv4Addr::new(192, 168, 100, 21),
        Ipv4Addr::new(192, 168, 169, 2),
    );
    assert_eq!(
        addresses,
        [
            ("Wi-Fi".to_string(), first),
            ("Wi-Fi 2".into(), second),
            ("Wi-Fi 3".into(), third),
        ],
        "an adapter with only a gateway has no address"
    );
    assert_eq!(pick_address("Wi-Fi 2", &addresses), Ok(Some(second)));
    assert_eq!(pick_address("Wi-Fi 9", &addresses), Ok(None));

    let mut adapters = parse_netsh_interfaces(
        "    Name                   : Wi-Fi\n    State                  : connected\n    SSID                   : ActionCam_7B12\n\n    Name                   : Wi-Fi 2\n    State                  : connected\n    SSID                   : Sightline_02\n",
    );
    (adapters[0].ipv4, adapters[1].ipv4) = (Some(first), Some(second));
    let joined = joined_cameras(&adapters);
    assert_eq!(joined.len(), 2);
    assert_eq!(
        (joined[1].ssid.as_str(), joined[1].adapter.as_str()),
        ("Sightline_02", "Wi-Fi 2")
    );
    assert!(joined.iter().all(|j| j.refused.is_none()));
    let key = |adapter: &str| {
        lumap_core::project::CameraKind::ActionCam {
            address: lumap_core::project::ACTIONCAM_ADDRESS.into(),
            adapter: Some(adapter.into()),
            exposure: None,
        }
        .stream_key()
    };
    assert_ne!(key(&joined[0].adapter), key(&joined[1].adapter));

    // Identical (gateway, ipv4) conflicts.
    adapters[1].ipv4 = Some(first);
    let why = joined_cameras(&adapters)[0].refused.clone().unwrap();
    assert!(why.contains("\"Wi-Fi 2\"") && why.contains("192.168.100.20"));
    let same = [("Wi-Fi".to_string(), first), ("Wi-Fi 2".into(), first)];
    assert!(pick_address("Wi-Fi", &same).is_err());

    // Two cameras on different gateways (e.g. 192.168.100.1 and 192.168.169.1) do not conflict.
    let diff_gw = vec![
        WifiAdapter {
            name: "Wi-Fi".into(),
            description: String::new(),
            state: "connected".into(),
            ssid: Some("ActionCam_1".into()),
            ipv4: Some(Ipv4Addr::new(192, 168, 100, 2)),
            gateway: Some(Ipv4Addr::new(192, 168, 100, 1)),
        },
        WifiAdapter {
            name: "Wi-Fi 2".into(),
            description: String::new(),
            state: "connected".into(),
            ssid: Some("ZC_M11_1065".into()),
            ipv4: Some(Ipv4Addr::new(192, 168, 169, 2)),
            gateway: Some(Ipv4Addr::new(192, 168, 169, 1)),
        },
    ];
    let cameras = joined_wifi_cameras(&diff_gw, is_camera_like_ssid);
    assert_eq!(cameras.len(), 2);
    assert!(cameras.iter().all(|c| c.refused.is_none()));
    assert_eq!(cameras[0].gateway, Some(Ipv4Addr::new(192, 168, 100, 1)));
    assert_eq!(cameras[1].gateway, Some(Ipv4Addr::new(192, 168, 169, 1)));
}

#[test]
fn two_action_cameras_require_two_distinct_adapters() {
    let three = vec![
        WifiAdapter {
            name: "Wi-Fi".into(),
            description: "Built-in".into(),
            state: "connected".into(),
            ssid: Some("StudioPhoneAP".into()),
            ipv4: None,
            gateway: None,
        },
        WifiAdapter {
            name: "Wi-Fi 2".into(),
            description: "USB A".into(),
            state: "disconnected".into(),
            ssid: None,
            ipv4: None,
            gateway: None,
        },
        WifiAdapter {
            name: "Wi-Fi 3".into(),
            description: "USB B".into(),
            state: "disconnected".into(),
            ssid: None,
            ipv4: None,
            gateway: None,
        },
    ];
    let first = advise_adapter(&three, Some("StudioPhoneAP"), None, &[]).unwrap();
    assert_eq!(first.adapter_name, "Wi-Fi 2");
    let second =
        advise_adapter(&three, Some("StudioPhoneAP"), None, &[first.adapter_name]).unwrap();
    assert_eq!(second.adapter_name, "Wi-Fi 3");
    let err = advise_adapter(
        &three,
        Some("StudioPhoneAP"),
        None,
        &["Wi-Fi 2".into(), "Wi-Fi 3".into()],
    )
    .unwrap_err();
    assert!(err.contains("Main camera"));
}

#[test]
fn builds_escaped_wlan_profile_xml_and_rejects_invalid_inputs() {
    let tricky_ssid = "Cam & <One> \"2\" 'AP'";
    let tricky_pass = "P@ss<&>\"'1234";
    let xml = build_wlan_profile_xml(tricky_ssid, Some(tricky_pass)).unwrap();
    assert!(xml.contains("<name>Cam &amp; &lt;One&gt; &quot;2&quot; &apos;AP&apos;</name>"));
    assert!(xml.contains("<authentication>WPA2PSK</authentication>"));
    assert!(xml.contains("<encryption>AES</encryption>"));
    assert!(xml.contains("<keyMaterial>P@ss&lt;&amp;&gt;&quot;&apos;1234</keyMaterial>"));
    assert!(!xml.contains(tricky_pass));

    let open_xml = build_wlan_profile_xml("ActionCam_7B12", None).unwrap();
    assert!(open_xml.contains("<authentication>open</authentication>"));
    assert!(open_xml.contains("<encryption>none</encryption>"));
    assert!(!open_xml.contains("<sharedKey>"));
    assert!(open_xml.contains("<hex>416374696F6E43616D5F37423132</hex>"));

    assert!(build_wlan_profile_xml("", Some("12345678")).is_err());
    assert!(build_wlan_profile_xml("   ", Some("12345678")).is_err());
    assert!(build_wlan_profile_xml("Cam\nAP", Some("12345678")).is_err());

    let bad_pass = "secret\x00pass";
    let err = build_wlan_profile_xml("ZC_M11_1", Some(bad_pass)).unwrap_err();
    assert!(!err.contains(bad_pass));
    assert!(!err.contains("secret"));
}

#[test]
fn temp_profile_file_cleans_up_on_drop() {
    let path = {
        let guard = profile::TempProfileFile::create("<WLANProfile/>").unwrap();
        let p = guard.path().to_path_buf();
        assert!(p.exists());
        p
    };
    assert!(!path.exists(), "TempProfileFile must delete itself on Drop");
}

#[test]
fn translates_common_netsh_failures_to_plain_english() {
    let missing_iface = friendly_netsh_join_error(
        "Wi-Fi 2",
        "ZC_M11_1",
        "There is no wireless interface on the system.",
    );
    assert!(missing_iface.contains("Could not find Wi-Fi adapter"));

    let radio_off = friendly_netsh_join_error(
        "Wi-Fi 2",
        "ZC_M11_1",
        "The interface is powered off (software off).",
    );
    assert!(radio_off.contains("Wi-Fi is turned off"));

    let no_prof = friendly_netsh_join_error(
        "Wi-Fi 2",
        "ZC_M11_1",
        "There is no profile \"ZC_M11_1\" assigned to the specified interface.",
    );
    assert!(no_prof.contains("No saved Wi-Fi profile"));

    let bad_auth = friendly_netsh_join_error(
        "Wi-Fi 2",
        "ZC_M11_1",
        "Authentifizierung fehlgeschlagen: invalid security key",
    );
    assert!(bad_auth.contains("authentication failed or timed out"));
}

#[test]
fn join_validation_rejects_empty_ssid_and_never_leaks_password() {
    assert!(join_network_with_password("Wi-Fi 2", "", Some("12345678")).is_err());
    assert!(join_network_with_password("", "ZC_M11_1", Some("12345678")).is_err());
    let secret = "SuperSecret\tPass";
    let err = join_network_with_password("Wi-Fi 2", "ZC_M11_1", Some(secret)).unwrap_err();
    assert!(!err.contains("SuperSecret"));
}

fn adapters_from_netsh(ifaces_text: &str, addrs_text: &str) -> Vec<WifiAdapter> {
    let mut adapters = parse_netsh_interfaces(ifaces_text);
    let addrs = parse_netsh_interface_addresses(addrs_text);
    for a in &mut adapters {
        if let Some((_, addr)) = addrs.iter().find(|(name, _)| *name == a.name) {
            a.ipv4 = addr.ipv4;
            a.gateway = addr.gateway;
        }
    }
    adapters
}

const IFACE_DISCONNECTED: &str = "\
    Name                   : Wi-Fi 2
    State                  : disconnected
";

const IFACE_CONNECTED_ZC: &str = "\
    Name                   : Wi-Fi 2
    State                  : connected
    SSID                   : ZC_M11_0123456789ab
";

const IFACE_CONNECTED_OTHER: &str = "\
    Name                   : Wi-Fi 2
    State                  : connected
    SSID                   : HomeWifi
";

const ADDR_ZC: &str = "\
Configuration for interface \"Wi-Fi 2\"
    IP Address:                           192.168.169.2
    Subnet Prefix:                        192.168.169.0/24 (mask 255.255.255.0)
    Default Gateway:                      192.168.169.1
";

#[test]
fn wait_for_join_succeeds_immediately_from_netsh_text() {
    let mut calls = 0;
    let mut sleeps = 0;
    let res = wait_for_join(
        "Wi-Fi 2",
        "ZC_M11_0123456789ab",
        std::time::Duration::from_secs(15),
        std::time::Duration::from_millis(400),
        || {
            calls += 1;
            Ok(adapters_from_netsh(IFACE_CONNECTED_ZC, ADDR_ZC))
        },
        |_| sleeps += 1,
    );
    assert_eq!(
        res,
        Ok("Connected \"Wi-Fi 2\" to \"ZC_M11_0123456789ab\"".into())
    );
    assert_eq!((calls, sleeps), (1, 0));
}

#[test]
fn wait_for_join_succeeds_after_three_asks() {
    let mut calls = 0;
    let mut sleeps = 0;
    let res = wait_for_join(
        "Wi-Fi 2",
        "ZC_M11_0123456789ab",
        std::time::Duration::from_secs(15),
        std::time::Duration::from_millis(400),
        || {
            calls += 1;
            if calls < 3 {
                Ok(adapters_from_netsh(IFACE_DISCONNECTED, ""))
            } else {
                Ok(adapters_from_netsh(IFACE_CONNECTED_ZC, ADDR_ZC))
            }
        },
        |_| sleeps += 1,
    );
    assert!(res.is_ok());
    assert_eq!((calls, sleeps), (3, 2));
}

#[test]
fn wait_for_join_times_out_with_plain_english_message() {
    let mut sleeps = 0;
    let err = wait_for_join(
        "Wi-Fi 2",
        "ZC_M11_0123456789ab",
        std::time::Duration::from_secs(1),
        std::time::Duration::from_millis(400),
        || Ok(adapters_from_netsh(IFACE_DISCONNECTED, "")),
        |_| sleeps += 1,
    )
    .unwrap_err();
    assert_eq!(
        err,
        "Windows did not join ZC_M11_0123456789ab. The password may be wrong, or the camera is too far away."
    );
    assert!(sleeps > 0);
}

#[test]
fn wait_for_join_ignores_wrong_ssid_until_timeout() {
    let err = wait_for_join(
        "Wi-Fi 2",
        "ZC_M11_0123456789ab",
        std::time::Duration::from_millis(800),
        std::time::Duration::from_millis(400),
        || Ok(adapters_from_netsh(IFACE_CONNECTED_OTHER, ADDR_ZC)),
        |_| {},
    )
    .unwrap_err();
    assert!(err.contains("Windows did not join ZC_M11_0123456789ab."));
}

#[test]
fn wait_for_join_waits_for_ipv4_address_even_when_connected() {
    let mut calls = 0;
    let res = wait_for_join(
        "Wi-Fi 2",
        "ZC_M11_0123456789ab",
        std::time::Duration::from_millis(800),
        std::time::Duration::from_millis(400),
        || {
            calls += 1;
            Ok(adapters_from_netsh(IFACE_CONNECTED_ZC, ""))
        },
        |_| {},
    );
    assert!(res.is_err());
    assert!(calls >= 2);
}

#[test]
fn parses_netsh_profile_names_for_safe_cleanup() {
    let output = "\
Profiles on interface Wi-Fi 2:

Group policy profiles (read only)
---------------------------------
    <None>

User profiles
-------------
    All User Profile     : HomeWifi
    Current User Profile : ZC_M11_0123456789ab
";
    assert_eq!(
        parse_profile_names(output),
        vec!["HomeWifi".to_string(), "ZC_M11_0123456789ab".to_string()]
    );
}

#[test]
fn wait_for_join_recognises_localized_connected_state() {
    let german = "\
    Name                   : Wi-Fi 2
    Status                 : verbunden
    SSID                   : ZC_M11_0123456789ab
";
    let res = wait_for_join(
        "Wi-Fi 2",
        "ZC_M11_0123456789ab",
        std::time::Duration::from_secs(1),
        std::time::Duration::from_millis(400),
        || Ok(adapters_from_netsh(german, ADDR_ZC)),
        |_| {},
    );
    assert!(res.is_ok(), "localized connected state must match: {res:?}");
}
