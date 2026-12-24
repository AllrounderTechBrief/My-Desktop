#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
fn main() {
    if std::env::args().any(|a| a == "--mcp") {
        return my_workdesk_lib::mcp_main();
    }
    my_workdesk_lib::run()
}
