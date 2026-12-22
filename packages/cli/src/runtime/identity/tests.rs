use crate::runtime::Runner;

#[test]
fn an_offline_run_has_another_environment_so_its_extractions_are_never_reused_online() {
    let definition = serde_json::json!({"id": "probe", "extractor": {"command": ["probe"]}});
    let online = Runner::new(std::env::temp_dir(), false);
    let offline = online.clone().with_network(crate::network::Policy {
        remote: false,
        offline: true,
    });
    assert_ne!(online.fingerprint(&definition).unwrap(), offline.fingerprint(&definition).unwrap());
}
