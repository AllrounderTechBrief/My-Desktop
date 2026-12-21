# Voice assistant test report

## Current verification

| Area | Status | Evidence |
|---|---|---|
| TypeScript typecheck and production frontend build | PASS | `npm run build` |
| Deterministic intent parsing | IMPLEMENTED / NOT EXECUTED | Existing Rust unit tests plus new desktop-target tests are present |
| Safe application/URL/folder resolution | IMPLEMENTED / NOT EXECUTED | `desktop.rs` unit tests are present |
| Ollama unavailable fallback | IMPLEMENTED / NOT LIVE-TESTED | The local inventory check returns unavailable; Ollama was not running during this run |
| Rust compile | FAIL / BLOCKED | `whisper-rs-sys` CMake/MSBuild install target exits 1 after the toolchain's 5-minute build window with no compiler diagnostic |
| Rust test suite | NOT RUN | Blocked by the native Whisper build above |
| Live microphone transcription | NOT TESTED | No live microphone acceptance run was performed |
| Wake word | NOT TESTED | Requires a live microphone and Windows speech recognizer or enrolled Rustpotter model |
| Windows executable/package rebuild | NOT TESTED | Existing package is from the prior source state |

## Safe manual acceptance

1. Start the app and download Tiny English in Settings > Voice.
2. Say `Open Calculator`; verify Calculator opens and the assistant reports success.
3. Say `Open my Downloads folder`; verify Explorer opens Downloads.
4. Say `Search my computer for <test filename>`; verify results are shown without file changes.
5. Say `Create a task to test voice`; verify the confirmation appears before creation.
6. Start Ollama with a small local model, choose Auto or Ollama only, and ask `List my open tasks`.
7. Cancel a recording with Escape and verify the microphone stops.

Do not use real email send/delete operations or destructive file operations as acceptance tests.
