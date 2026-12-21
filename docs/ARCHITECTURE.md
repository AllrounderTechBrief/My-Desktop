# Voice assistant architecture

WorkDesk keeps fast commands and open-ended conversation separate.

## Command mode

`VoiceOverlay` and `AssistantPage` call the Tauri voice commands. Rust captures 16 kHz mono audio with CPAL, applies VAD when selected, and transcribes with a verified Whisper model. `voice_intent.rs` parses recognisable phrases without an LLM. Read-only operations execute immediately; task, reminder, note, completion and snooze writes produce a confirmation action.

## Desktop tool boundary

`desktop.rs` is the controlled desktop layer. It provides:

- a fixed executable allowlist for Calculator, Notepad, Paint, File Explorer, Chrome, Edge and Outlook;
- `http`/`https` URL validation and supported website aliases;
- existing-folder validation for Desktop, Documents, Downloads, Pictures, Music, Videos and explicit paths;
- bounded, read-only search of common user folders (4,000 entries / depth 4 / 20 results).

No assistant tool exposes shell, PowerShell, CMD, Python, arbitrary executable paths, credentials, cookies or remote desktop control.

## Conversation mode

When enabled, `voice_ai.rs` checks Ollama's local `/api/tags` endpoint. If a local model is available, it calls Ollama `/api/chat` with registered tools. Each returned tool name and argument is validated in Rust before execution. The tool loop is capped at four rounds, and the final reply is generated only after actual tool results are returned. Auto mode falls back to the existing local llama.cpp server when Ollama is unavailable.

Registered Ollama tools currently include `open_application`, `open_website`, `open_folder`, `search_files`, `list_tasks`, and a confirmation-only `create_task` preparation tool.

## Reference projects

The design was informed by Wyzer AI's local Ollama/tool architecture and the fully-offline Windows voice agent's CPU-first STT, VAD, hotkey, SQLite-memory and tool-boundary ideas. WorkDesk uses its existing Tauri/Rust architecture; no reference application code was copied into this project.
