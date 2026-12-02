use ssl_checker_macros::Service;

#[derive(Service)]
struct ExampleService;

#[test]
fn dcl_matches_service_name() {
    assert_eq!(ExampleService::dcl, "ExampleService");
}
