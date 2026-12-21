# WorkDesk voice assistant

WorkDesk has a local-first voice pipeline:

`microphone -> CPAL capture/VAD -> Whisper -> deterministic intent parser -> validated action -> Windows SAPI speech`

Push-to-talk is the default. The shortcut is configured in Settings > Voice and defaults to `Ctrl+Shift+Space`. Optional wake-word listening is off until enabled. Raw microphone audio is kept in memory for the active transcription and is not written to conversation history.

## First run

1. Open Settings > Voice and download the Tiny English Whisper model.
2. Check that Windows reports a microphone as ready.
3. Use the Assistant page, the dock Voice button, or hold the global shortcut.
4. Say a command and release. The microphone stops before transcription.

## Local conversational AI

Ollama is preferred when it is running at `http://127.0.0.1:11434` and has a model installed. For this laptop class, start with a small quantised model such as:

```powershell
ollama pull llama3.2:3b
```

Select Auto, Ollama only, or the bundled fallback in Settings > Voice. Auto keeps ordinary commands working when Ollama is stopped. The bundled Phi-4-mini/llama.cpp fallback remains available for an entirely packaged setup, but it is a large optional download.

## Commands

Examples:

- `Open Calculator`, `Open Notepad`, `Open Chrome`
- `Open Gmail`, `Open Teams`, `Open https://example.com`
- `Open my Downloads folder`, `Open Documents`
- `Search my computer for project brief`
- `Create a task to call Mum tomorrow`
- `Show overdue tasks`, `What is on my day?`
- `Find my latest emails`, `Show my calendar`

Application launching uses a fixed allowlist. Folder and file opening requires an existing path or a known user folder. Search is bounded to common user folders and is read-only.

## Troubleshooting

- If no microphone is found, open Windows Microphone Settings from the Voice settings page.
- If a model is missing, download a Whisper model before using the microphone.
- If Ollama is unavailable, use deterministic commands or start Ollama. The app does not require a cloud API.
- If the app says a target is not permitted, save it as a WorkDesk shortcut or use one of the supported application/site aliases.
