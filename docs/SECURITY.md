# Voice assistant security

- Default mode is push-to-talk. Wake-word listening is opt-in and visibly indicated.
- Microphone audio is not persisted as a recording and is not sent to a cloud API by the voice pipeline.
- Ollama is contacted only at `127.0.0.1`; its availability does not enable network access to arbitrary hosts.
- URLs must use `http` or `https`. `javascript:`, `file:`, `data:`, shell and settings schemes are rejected by the safe target layer.
- Applications are launched only from a fixed executable allowlist.
- File search is bounded and read-only. No delete tool is registered. File modifications, email sends and calendar deletions are not exposed to the assistant.
- WorkDesk task, note, reminder, completion and snooze actions require an explicit confirmation in the UI.
- Ollama tool names are checked against the Rust registry. Unknown tools and oversized arguments are rejected.
- Mail remains read-only. Authentication material stays in the existing Windows Credential Manager integration.
- Conversation history is kept in the current UI session unless the existing WorkDesk storage is explicitly used by another feature; raw microphone buffers are not added to it.

The reference projects used for architectural comparison are linked in `ARCHITECTURE.md`. Their code and licenses were not copied into WorkDesk.
