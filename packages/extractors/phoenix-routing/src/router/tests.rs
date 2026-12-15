#[test]
fn names_resources_as_phoenix_does() {
    assert_eq!(
        super::resource_name("ShopWeb.Admin.UserProfileController", "Controller"),
        "user_profile"
    );
    assert_eq!(super::underscore("HTTPClient"), "http_client");
    assert_eq!(super::underscore("APIKey2Token"), "api_key2_token");
}
